mod beeper;
pub mod rom;

use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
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

/// Lets other pages (the home gallery) open a ROM in the emulator directly.
struct EmulatorHandle(WeakEntity<EmulatorPage>);

impl Global for EmulatorHandle {}

/// Loads the ROM at `index` in [`rom::library`], stopped and ready to start.
pub fn select_rom(index: usize, cx: &mut App) {
    if index >= rom::library().len() {
        return;
    }
    if let Some(page) = cx.try_global::<EmulatorHandle>().and_then(|h| h.0.upgrade()) {
        page.update(cx, |page, cx| {
            page.transport = Transport::Stopped;
            page.load_rom(index, cx);
            cx.notify();
        });
    }
}

const SPEAKER: &str = r#"<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"/>"#;

fn lucide(paths: &str) -> Icon {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{paths}</svg>"#
    );
    Icon::default().data(svg.as_bytes())
}

/// Lucide "volume-2": speaker with sound waves.
fn sound_on_icon() -> Icon {
    lucide(&format!(r#"{SPEAKER}<path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.364 18.364a9 9 0 0 0 0-12.728"/>"#))
}

/// Lucide "volume-x": speaker crossed out.
fn sound_off_icon() -> Icon {
    lucide(&format!(r#"{SPEAKER}<line x1="22" x2="16" y1="9" y2="15"/><line x1="16" x2="22" y1="9" y2="15"/>"#))
}

/// Lucide "bug".
fn debug_icon() -> Icon {
    lucide(r#"<path d="M12 20v-9"/><path d="M14 7a4 4 0 0 1 4 4v3a6 6 0 0 1-12 0v-3a4 4 0 0 1 4-4z"/><path d="M14.12 3.88 16 2"/><path d="M21 21a4 4 0 0 0-3.81-4"/><path d="M21 5a4 4 0 0 1-3.55 3.97"/><path d="M22 13h-4"/><path d="M3 21a4 4 0 0 1 3.81-4"/><path d="M3 5a4 4 0 0 0 3.55 3.97"/><path d="M6 13H2"/><path d="M8 2l1.88 1.88"/><path d="M9 7.13V6a3 3 0 1 1 6 0v1.13"/>"#)
}

pub struct EmulatorPage {
    emulator: Chip8,
    rom: usize,
    transport: Transport,
    sound: beeper::SoundSwitch,
    /// Debug view toggle; what it switches on comes later.
    debug: bool,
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
        let (beeper, sound) = beeper::create();
        let mut page = Self {
            emulator: Chip8::with_beeper(beeper),
            sound,
            debug: false,
            rom: 0,
            transport: Transport::Stopped,
            focus_handle,
            _frame_task: frame_task,
        };
        page.load_rom(0, cx);
        cx.set_global(EmulatorHandle(cx.entity().downgrade()));
        // Leaving the page pauses the emulator; coming back leaves it paused.
        cx.observe_global::<crate::root::ActivePage>(|this, cx| {
            let left = cx.global::<crate::root::ActivePage>().0 != crate::page::Page::Emulator;
            if left && this.transport == Transport::Playing {
                this.toggle_pause(cx);
                cx.notify();
            }
        })
        .detach();
        page
    }

    fn load_rom(&mut self, index: usize, cx: &mut App) {
        self.rom = index;
        cx.set_global(SelectedRom(rom::library()[index].name.clone().into()));
        self.emulator.reset();
        self.emulator.load(&rom::library()[index].bytes);
        publish_beeper(self.emulator.beeper.is_on(), cx);
    }

    /// The keypad key for a keyboard key: the ROM's own binding first, then
    /// the default layout.
    fn pad_for(&self, key: &str) -> Option<usize> {
        rom::library()
            .get(self.rom)
            .and_then(|rom| rom.pad_for(key))
            .or_else(|| key_to_pad(key))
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

/// A labelled toggle in the top-right toolbar; `on` shows it pressed in.
fn toolbar_button(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let button = Button::new(id)
        .small()
        .icon(icon)
        .label(label)
        .accessibility_label(label)
        .on_click(on_click);
    if on { button.primary() } else { button.outline() }
}

/// How a keyboard key is written on its badge in the controls pane.
fn key_label(key: &str) -> String {
    match key {
        "up" => "↑".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "space" => "Space".into(),
        other => other.to_uppercase(),
    }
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
        let sound_enabled = self.sound.is_enabled();
        let debug = self.debug;
        let on = cx.theme().foreground;
        let off = cx.theme().background;
        let frame = cx.theme().muted_foreground;

        let screen_view = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                // Leave room around the screen for its border.
                let inset = px(10.);
                let cell = ((bounds.size.width - inset * 2.) / width as f32)
                    .min((bounds.size.height - inset * 2.) / height as f32);
                let origin = point(
                    bounds.origin.x + (bounds.size.width - cell * width as f32) / 2.,
                    bounds.origin.y + (bounds.size.height - cell * height as f32) / 2.,
                );
                let border_width = px(3.);
                window.paint_quad(fill(
                    Bounds::new(
                        point(origin.x - border_width, origin.y - border_width),
                        size(
                            cell * width as f32 + border_width * 2.,
                            cell * height as f32 + border_width * 2.,
                        ),
                    ),
                    frame,
                ));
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

        let muted = cx.theme().muted_foreground;
        let (border, key_bg) = (cx.theme().border, cx.theme().secondary);
        let pane = rom::library().get(self.rom).map(|rom| {
            let key_badge = move |text: String| {
                div()
                    .min_w(px(36.))
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .border_1()
                    .border_color(border)
                    .bg(key_bg)
                    .text_sm()
                    .text_center()
                    .child(text)
            };
            let controls = if rom.controls.is_empty() {
                v_flex().child(div().text_sm().text_color(muted).child("No special controls."))
            } else {
                rom.controls.iter().fold(v_flex().gap_1p5(), |list, control| {
                    let action = control
                        .action
                        .clone()
                        .unwrap_or_else(|| format!("Keypad {:X}", control.pad));
                    list.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(key_badge(key_label(&control.key)))
                            .child(div().text_sm().child(action)),
                    )
                })
            };
            v_flex()
                .id("emulator-rom-pane")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .gap_3()
                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(rom.name.clone()))
                .child(
                    v_flex()
                        .gap_2()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Controls"))
                        .child(controls)
                        .child(div().text_xs().text_color(muted).child(
                            "Every other key follows the default keypad layout: 1 2 3 4, Q W E R, A S D F, Z X C V.",
                        )),
                )
                .child(div().text_sm().child(rom.description.clone()))
                .children(rom.credits().map(|c| div().text_xs().text_color(muted).child(c)))
                .children(rom.notes.clone().map(|n| div().text_xs().text_color(muted).child(n)))
        });

        h_flex()
            .id("emulator-page")
            .key_context("Emulator")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, _| {
                if let Some(pad) = this.pad_for(&event.keystroke.key) {
                    this.emulator.keypress(pad, true);
                }
            }))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, _| {
                if let Some(pad) = this.pad_for(&event.keystroke.key) {
                    this.emulator.keypress(pad, false);
                }
            }))
            .size_full()
            .gap_3()
            .p_4()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap_3()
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
            )
            .child(
                v_flex()
                    .w(px(280.))
                    .flex_shrink_0()
                    .h_full()
                    .gap_3()
                    .pl_4()
                    .border_l_1()
                    .border_color(border)
                    .child(
                        h_flex()
                            .gap_1()
                            .justify_end()
                            .child(toolbar_button(
                                "emulator-sound",
                                if sound_enabled { sound_on_icon() } else { sound_off_icon() },
                                if sound_enabled { "Sound on" } else { "Sound off" },
                                sound_enabled,
                                cx.listener(|this, _, window, cx| {
                                    this.sound.set_enabled(!this.sound.is_enabled());
                                    this.focus_handle.focus(window, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(toolbar_button(
                                "emulator-debug",
                                debug_icon(),
                                "Debug",
                                debug,
                                cx.listener(|this, _, window, cx| {
                                    this.debug = !this.debug;
                                    this.focus_handle.focus(window, cx);
                                    cx.notify();
                                }),
                            )),
                    )
                    .children(pane),
            )
    }
}
