mod beeper;

use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::emulator::Chip8;
use crate::platform::clock::Instant;

const TICKS_PER_FRAME: usize = 10;
/// The delay and sound timers count down at 60 Hz.
const FRAMES_PER_SECOND: u64 = 60;
const NANOS_PER_SECOND: u64 = 1_000_000_000;
/// After a stall longer than this many frames, drop the backlog instead of
/// running a burst of catch-up frames.
const MAX_CATCH_UP_FRAMES: u64 = 3;

const ROMS: &[(&str, &[u8])] = &[
    ("IBM Logo", include_bytes!("../../../../roms/IBM_LOGO")),
    ("Pong", include_bytes!("../../../../roms/PONG")),
    ("Breakout", include_bytes!("../../../../roms/Breakout (by Carmelo Cortez0(1979).ch8")),
    ("Floppy Bird", include_bytes!("../../../../roms/Floppy Bird (by Micheal Wales)(2014).ch8")),
    ("Tank", include_bytes!("../../../../roms/TANK")),
    ("Tic-Tac-Toe", include_bytes!("../../../../roms/TICTAC")),
    ("Maze", include_bytes!("../../../../roms/MAZE")),
    ("Blinky", include_bytes!("../../../../roms/BLINKY")),
    ("15 Puzzle", include_bytes!("../../../../roms/15PUZZLE")),
];

/// Name of the loaded ROM, published for the status bar.
pub struct SelectedRom(pub SharedString);

impl Global for SelectedRom {}

/// Whether the beeper is on, published for the status bar.
pub struct BeeperStatus(pub bool);

impl Global for BeeperStatus {}

/// Publishes the beeper state, only when it changed so the status bar is not
/// redrawn every frame.
fn publish_beeper(on: bool, cx: &mut App) {
    if cx.try_global::<BeeperStatus>().map(|b| b.0) != Some(on) {
        cx.set_global(BeeperStatus(on));
    }
}

/// Transport state, like the keys of a cassette player.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Transport {
    Stopped,
    Playing,
    Paused,
}

/// Lucide's "rewind": two triangles pointing left.
const REWIND_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 6a2 2 0 0 0-3.414-1.414l-6 6a2 2 0 0 0 0 2.828l6 6A2 2 0 0 0 12 18z"/><path d="M22 6a2 2 0 0 0-3.414-1.414l-6 6a2 2 0 0 0 0 2.828l6 6A2 2 0 0 0 22 18z"/></svg>"#;

pub struct EmulatorPage {
    emulator: Chip8,
    rom: usize,
    transport: Transport,
    focus_handle: FocusHandle,
    _frame_task: Task<()>,
}

impl EmulatorPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let frame_task = cx.spawn(async move |this, cx: &mut AsyncApp| {
            // Deadlines come from a monotonic clock, not from sleeping a fixed
            // period after each frame, so work time and timer jitter cannot
            // accumulate into a slower-than-60 Hz drift.
            let start = Instant::now();
            let mut frames_done: u64 = 0;
            loop {
                let elapsed = start.elapsed().as_nanos() as u64;
                let frames_due = elapsed * FRAMES_PER_SECOND / NANOS_PER_SECOND;
                let behind = frames_due.saturating_sub(frames_done);
                if behind > 0 {
                    let run = behind.min(MAX_CATCH_UP_FRAMES);
                    frames_done = frames_due;
                    if this.update(cx, |this, cx| this.run_frames(run, cx)).is_err() {
                        break;
                    }
                }
                let next_frame = (frames_done + 1) * NANOS_PER_SECOND / FRAMES_PER_SECOND;
                let wait = next_frame.saturating_sub(start.elapsed().as_nanos() as u64);
                cx.background_executor()
                    .timer(Duration::from_nanos(wait.max(1_000_000)))
                    .await;
            }
        });
        let mut page = Self {
            emulator: Chip8::with_beeper(beeper::create()),
            rom: 0,
            transport: Transport::Stopped,
            focus_handle,
            _frame_task: frame_task,
        };
        page.load_rom(0, cx);
        page
    }

    fn load_rom(&mut self, index: usize, cx: &mut App) {
        self.rom = index;
        cx.set_global(SelectedRom(ROMS[index].0.into()));
        self.emulator.reset();
        self.emulator.load(ROMS[index].1);
        publish_beeper(self.emulator.beeper.is_on(), cx);
    }

    /// Starts, or resumes after a pause.
    fn play(&mut self, cx: &mut App) {
        self.transport = Transport::Playing;
        self.sync_beeper(cx);
    }

    /// Toggles between holding the program where it is (silent) and resuming.
    fn toggle_pause(&mut self, cx: &mut App) {
        self.transport = match self.transport {
            Transport::Playing => Transport::Paused,
            Transport::Paused => Transport::Playing,
            Transport::Stopped => return,
        };
        self.sync_beeper(cx);
    }

    /// Halts and puts the program back at its start, with a blank screen.
    fn stop(&mut self, cx: &mut App) {
        self.transport = Transport::Stopped;
        self.load_rom(self.rom, cx);
    }

    /// Goes back to the start of the program; keeps playing if it was playing.
    fn rewind(&mut self, cx: &mut App) {
        self.load_rom(self.rom, cx);
        self.sync_beeper(cx);
    }

    /// The beeper sounds only while playing and the sound timer is running.
    fn sync_beeper(&mut self, cx: &mut App) {
        let beeping = self.transport == Transport::Playing && self.emulator.st > 0;
        if beeping != self.emulator.beeper.is_on() {
            if beeping {
                self.emulator.beeper.turn_on();
            } else {
                self.emulator.beeper.turn_off();
            }
        }
        publish_beeper(self.emulator.beeper.is_on(), cx);
    }

    fn run_frames(&mut self, frames: u64, cx: &mut Context<Self>) {
        if self.transport != Transport::Playing {
            return;
        }
        for _ in 0..frames {
            self.step_frame();
        }
        publish_beeper(self.emulator.beeper.is_on(), cx);
        cx.notify();
    }

    fn step_frame(&mut self) {
        for _ in 0..TICKS_PER_FRAME {
            self.emulator.tick();
        }
        self.emulator.tick_timers();
    }
}

/// One cassette-style key: `latched` shows it pressed in, like the key that
/// is currently down on a tape deck.
fn transport_button(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    latched: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let button = Button::new(id)
        .icon(icon)
        .tooltip(label)
        .accessibility_label(label)
        .disabled(disabled)
        .on_click(on_click);
    if latched { button.primary() } else { button.outline() }
}

/// Maps a key to the CHIP-8 hex keypad: the left QWERTY block mirrors the
/// original 4x4 layout.
fn key_to_pad(key: &str) -> Option<usize> {
    Some(match key {
        "1" => 0x1,
        "2" => 0x2,
        "3" => 0x3,
        "4" => 0xC,
        "q" => 0x4,
        "w" => 0x5,
        "e" => 0x6,
        "r" => 0xD,
        "a" => 0x7,
        "s" => 0x8,
        "d" => 0x9,
        "f" => 0xE,
        "z" => 0xA,
        "x" => 0x0,
        "c" => 0xB,
        "v" => 0xF,
        _ => return None,
    })
}

impl Render for EmulatorPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = self.emulator.display.screen;
        let (width, height) = (self.emulator.display.width, self.emulator.display.height);
        let transport = self.transport;
        let on = cx.theme().foreground;
        let off = cx.theme().background;

        let screen_view = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let cell = (bounds.size.width / width as f32).min(bounds.size.height / height as f32);
                let origin = point(
                    bounds.origin.x + (bounds.size.width - cell * width as f32) / 2.,
                    bounds.origin.y + (bounds.size.height - cell * height as f32) / 2.,
                );
                window.paint_quad(fill(
                    Bounds::new(origin, size(cell * width as f32, cell * height as f32)),
                    off,
                ));
                for (x, column) in screen.iter().enumerate() {
                    for (y, lit) in column.iter().enumerate() {
                        if *lit {
                            let top_left = point(origin.x + cell * x as f32, origin.y + cell * y as f32);
                            window.paint_quad(fill(Bounds::new(top_left, size(cell, cell)), on));
                        }
                    }
                }
            },
        )
        .absolute()
        .size_full();

        let roms = ROMS.iter().enumerate().fold(h_flex().gap_2().flex_wrap(), |row, (i, (name, _))| {
            let button = Button::new(("rom", i)).label(*name);
            let button = if i == self.rom { button.primary() } else { button.outline() };
            row.child(button.on_click(cx.listener(move |this, _, window, cx| {
                this.load_rom(i, cx);
                this.focus_handle.focus(window, cx);
                cx.notify();
            })))
        });

        v_flex()
            .id("emulator-page")
            .key_context("Emulator")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, _| {
                if let Some(pad) = key_to_pad(&event.keystroke.key) {
                    this.emulator.keypress(pad, true);
                }
            }))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, _| {
                if let Some(pad) = key_to_pad(&event.keystroke.key) {
                    this.emulator.keypress(pad, false);
                }
            }))
            .size_full()
            .gap_3()
            .p_4()
            .child(roms)
            .child(div().relative().flex_1().min_h_0().overflow_hidden().child(screen_view))
            .child(
                h_flex()
                    .gap_1()
                    .justify_center()
                    .child(transport_button(
                        "emulator-rewind",
                        Icon::default().data(REWIND_ICON),
                        "Rewind",
                        false,
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.rewind(cx);
                            this.focus_handle.focus(window, cx);
                            cx.notify();
                        }),
                    ))
                    .child(transport_button(
                        "emulator-play",
                        IconName::Play.into(),
                        "Start",
                        transport == Transport::Playing,
                        transport == Transport::Playing,
                        cx.listener(|this, _, window, cx| {
                            this.play(cx);
                            this.focus_handle.focus(window, cx);
                            cx.notify();
                        }),
                    ))
                    .child(transport_button(
                        "emulator-pause",
                        IconName::Pause.into(),
                        if transport == Transport::Paused { "Resume" } else { "Pause" },
                        transport == Transport::Paused,
                        transport == Transport::Stopped,
                        cx.listener(|this, _, window, cx| {
                            this.toggle_pause(cx);
                            this.focus_handle.focus(window, cx);
                            cx.notify();
                        }),
                    ))
                    .child(transport_button(
                        "emulator-stop",
                        IconName::Square.into(),
                        "Stop",
                        transport == Transport::Stopped,
                        transport == Transport::Stopped,
                        cx.listener(|this, _, window, cx| {
                            this.stop(cx);
                            this.focus_handle.focus(window, cx);
                            cx.notify();
                        }),
                    )),
            )
    }
}
