use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::emulator::Chip8;

const TICKS_PER_FRAME: usize = 10;
const FRAME: Duration = Duration::from_micros(16_667);

const ROMS: &[(&str, &[u8])] = &[
    ("IBM Logo", include_bytes!("../../../roms/IBM_LOGO")),
    ("Pong", include_bytes!("../../../roms/PONG")),
    ("Breakout", include_bytes!("../../../roms/Breakout (by Carmelo Cortez0(1979).ch8")),
    ("Floppy Bird", include_bytes!("../../../roms/Floppy Bird (by Micheal Wales)(2014).ch8")),
    ("Tank", include_bytes!("../../../roms/TANK")),
    ("Tic-Tac-Toe", include_bytes!("../../../roms/TICTAC")),
    ("Maze", include_bytes!("../../../roms/MAZE")),
    ("Blinky", include_bytes!("../../../roms/BLINKY")),
    ("15 Puzzle", include_bytes!("../../../roms/15PUZZLE")),
];

/// Name of the loaded ROM, published for the status bar.
pub struct SelectedRom(pub SharedString);

impl Global for SelectedRom {}

pub struct EmulatorPage {
    emulator: Chip8,
    rom: usize,
    paused: bool,
    focus_handle: FocusHandle,
    _frame_task: Task<()>,
}

impl EmulatorPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let frame_task = cx.spawn(async move |this, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(FRAME).await;
                if this.update(cx, |this, cx| this.step_frame(cx)).is_err() {
                    break;
                }
            }
        });
        let mut page = Self {
            emulator: Chip8::new(),
            rom: 0,
            paused: false,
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
    }

    fn step_frame(&mut self, cx: &mut Context<Self>) {
        if self.paused {
            return;
        }
        for _ in 0..TICKS_PER_FRAME {
            self.emulator.tick();
        }
        self.emulator.tick_timers();
        cx.notify();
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
            .child(
                h_flex().gap_2().child(
                    Button::new("emulator-pause")
                        .outline()
                        .label(if self.paused { "Resume" } else { "Pause" })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.paused = !this.paused;
                            this.focus_handle.focus(window, cx);
                            cx.notify();
                        })),
                ),
            )
            .child(div().relative().flex_1().min_h_0().overflow_hidden().child(screen_view))
    }
}
