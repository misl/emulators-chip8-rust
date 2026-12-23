mod beeper;
pub mod rom;

use std::collections::HashSet;
use std::time::Duration;

use gpui_kit::component::{
    input::{Input, InputEvent, InputState},
    scroll::Scrollbar,
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::emulator::disassembler;
use crate::emulator::{Chip8, PROG_ADDR};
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

/// The registers the debug view shows, copied so a step can be compared with
/// what came before it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Regs {
    v: [u8; 16],
    i: u16,
    pc: u16,
    sp: u16,
    dt: u8,
    st: u8,
}

impl Regs {
    fn of(emulator: &Chip8) -> Self {
        Self {
            v: emulator.v,
            i: emulator.i,
            pc: emulator.pc,
            sp: emulator.sp,
            dt: emulator.dt,
            st: emulator.st,
        }
    }
}

/// The instruction that ran last, and the registers from just before it.
#[derive(Clone, Copy)]
struct LastStep {
    pc: u16,
    before: Regs,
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

/// Lucide "step-forward".
fn step_icon() -> Icon {
    lucide(r#"<line x1="19" x2="19" y1="5" y2="19"/><polygon points="5 4 15 12 5 20 5 4"/>"#)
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
    listing: Vec<disassembler::Line>,
    last: Option<LastStep>,
    /// Single steps since the timers last ticked.
    steps: usize,
    /// Addresses the emulator stops at, just before executing them.
    breakpoints: HashSet<u16>,
    /// Set when running resumes, so the instruction sitting on a breakpoint
    /// executes once instead of stopping again at once.
    just_resumed: bool,
    list_scroll: UniformListScrollHandle,
    /// Search box above the disassembly: finds instructions by mnemonic.
    search: Entity<InputState>,
    /// Listing rows whose instruction contains the search text, in order.
    matches: Vec<usize>,
    /// Which of `matches` is the current one.
    match_pos: Option<usize>,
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
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find instruction (e.g. DRW)"));
        cx.subscribe(&search, |this, _, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                this.recompute_matches(cx);
                this.match_pos = None;
                this.goto_match(true);
                cx.notify();
            }
            InputEvent::PressEnter { shift, .. } => {
                this.goto_match(!*shift);
                cx.notify();
            }
            _ => {}
        })
        .detach();
        let mut page = Self {
            emulator: Chip8::with_beeper(beeper),
            sound,
            debug: false,
            listing: Vec::new(),
            last: None,
            steps: 0,
            breakpoints: HashSet::new(),
            just_resumed: false,
            list_scroll: UniformListScrollHandle::new(),
            search,
            matches: Vec::new(),
            match_pos: None,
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
        if index != self.rom {
            self.breakpoints.clear();
        }
        self.rom = index;
        cx.set_global(SelectedRom(rom::library()[index].name.clone().into()));
        self.emulator.reset();
        self.emulator.load(&rom::library()[index].bytes);
        self.listing = disassembler::listing(&rom::library()[index].bytes, PROG_ADDR);
        self.last = None;
        self.steps = 0;
        self.recompute_matches(cx);
        self.match_pos = None;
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
        self.just_resumed = true;
        self.transport = Transport::Playing;
        self.sync_beeper(cx);
    }

    /// Toggles between holding the program where it is (silent) and resuming.
    fn toggle_pause(&mut self, cx: &mut App) {
        self.transport = match self.transport {
            Transport::Playing => Transport::Paused,
            Transport::Paused => {
                self.just_resumed = true;
                Transport::Playing
            }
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
            if self.step_frame() {
                // Stopped at a breakpoint: pause there and show it.
                self.transport = Transport::Paused;
                self.sync_beeper(cx);
                self.reveal_pc();
                break;
            }
        }
        publish_beeper(self.emulator.beeper.is_on(), cx);
        cx.notify();
    }

    /// Runs one instruction; with the debug view on, remembers which one and
    /// the registers before it.
    fn tick_tracked(&mut self) {
        if self.debug {
            let pc = self.emulator.pc;
            let before = Regs::of(&self.emulator);
            self.emulator.tick();
            self.last = Some(LastStep { pc, before });
        } else {
            self.emulator.tick();
        }
    }

    /// Executes exactly one instruction. Starts a stopped ROM and leaves it
    /// paused. The timers tick once per frame's worth of steps, as when running.
    fn step(&mut self, cx: &mut App) {
        if self.transport == Transport::Playing {
            return;
        }
        self.transport = Transport::Paused;
        self.tick_tracked();
        self.steps += 1;
        if self.steps >= TICKS_PER_FRAME {
            self.steps = 0;
            self.emulator.tick_timers();
        }
        self.sync_beeper(cx);
        self.reveal_pc();
    }

    /// Rebuilds the list of rows whose instruction contains the search text
    /// (ignoring case).
    fn recompute_matches(&mut self, cx: &App) {
        let query = self.search.read(cx).value().trim().to_lowercase();
        self.matches = if query.is_empty() {
            Vec::new()
        } else {
            self.listing
                .iter()
                .enumerate()
                .filter(|(_, line)| line.text.to_lowercase().contains(&query))
                .map(|(row, _)| row)
                .collect()
        };
    }

    /// Moves to the next (or previous) match, wrapping around, and scrolls
    /// to it. With no current match it starts from the instruction at the
    /// program counter.
    fn goto_match(&mut self, forward: bool) {
        let count = self.matches.len();
        if count == 0 {
            self.match_pos = None;
            return;
        }
        let pos = match self.match_pos {
            Some(pos) if forward => (pos + 1) % count,
            Some(pos) => (pos + count - 1) % count,
            None => {
                let pc = self.last.map_or(self.emulator.pc, |last| last.pc);
                let here = usize::from(pc.saturating_sub(PROG_ADDR) / 2);
                if forward {
                    self.matches.iter().position(|row| *row >= here).unwrap_or(0)
                } else {
                    self.matches.iter().rposition(|row| *row < here).unwrap_or(count - 1)
                }
            }
        };
        self.match_pos = Some(pos);
        self.list_scroll
            .scroll_to_item(self.matches[pos], ScrollStrategy::Center);
    }

    fn toggle_breakpoint(&mut self, addr: u16) {
        if !self.breakpoints.remove(&addr) {
            self.breakpoints.insert(addr);
        }
    }

    /// Scrolls the listing to the last executed instruction (or the next one
    /// before anything has run).
    fn reveal_pc(&self) {
        let pc = self.last.map_or(self.emulator.pc, |last| last.pc);
        let row = usize::from(pc.saturating_sub(PROG_ADDR) / 2);
        if row < self.listing.len() {
            self.list_scroll.scroll_to_item(row, ScrollStrategy::Center);
        }
    }

    /// Runs one frame's worth of instructions. Returns true if it stopped early
    /// because the next instruction has a breakpoint.
    fn step_frame(&mut self) -> bool {
        for _ in 0..TICKS_PER_FRAME {
            if !self.just_resumed && self.breakpoints.contains(&self.emulator.pc) {
                return true;
            }
            self.just_resumed = false;
            self.tick_tracked();
        }
        self.emulator.tick_timers();
        false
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
        "enter" => "Enter".into(),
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

impl EmulatorPage {
    /// Registers on top (the ones the last instruction changed are marked),
    /// the disassembled ROM below with the last executed line marked.
    fn debug_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let changed_bg = theme.warning.opacity(0.35);
        let executed_bg = theme.list_active;
        let (dot, dot_hover) = (theme.danger, theme.danger.opacity(0.3));
        let (match_bg, current_match_bg) = (theme.accent, theme.primary.opacity(0.35));
        let mono = theme.mono_font_family.clone();

        let now = Regs::of(&self.emulator);
        let before = self.last.map(|last| last.before);
        // PC moves on every instruction, so only a jump, call, return or skip
        // counts as a change to it.
        let mut cells: Vec<(String, String, bool)> = (0..16)
            .map(|n| {
                let changed = before.is_some_and(|b| b.v[n] != now.v[n]);
                (format!("V{n:X}"), format!("{:02X}", now.v[n]), changed)
            })
            .collect();
        cells.push(("I".into(), format!("{:03X}", now.i), before.is_some_and(|b| b.i != now.i)));
        cells.push((
            "PC".into(),
            format!("{:03X}", now.pc),
            before.is_some_and(|b| now.pc != b.pc.wrapping_add(2)),
        ));
        cells.push(("SP".into(), format!("{:X}", now.sp), before.is_some_and(|b| b.sp != now.sp)));
        cells.push(("DT".into(), format!("{:02X}", now.dt), before.is_some_and(|b| b.dt != now.dt)));
        cells.push(("ST".into(), format!("{:02X}", now.st), before.is_some_and(|b| b.st != now.st)));

        let registers = cells.into_iter().fold(
            h_flex().flex_wrap().gap_1().font_family(mono.clone()).text_sm(),
            |grid, (name, value, changed)| {
                grid.child(
                    h_flex()
                        .w(px(84.))
                        .gap_1p5()
                        .px_1p5()
                        .py_0p5()
                        .rounded_md()
                        .when(changed, |cell| cell.bg(changed_bg))
                        .child(div().w(px(22.)).text_color(muted).child(name))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(value)),
                )
            },
        );

        let list = uniform_list(
            "emulator-disassembly",
            self.listing.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let next = this.emulator.pc;
                let executed = this.last.map(|last| last.pc);
                range
                    .filter_map(|ix| this.listing.get(ix).map(|line| (ix, line)))
                    .map(|(ix, line)| {
                        let addr = line.addr;
                        let current = this.match_pos.map(|pos| this.matches[pos]) == Some(ix);
                        let is_match = this.matches.binary_search(&ix).is_ok();
                        let has_breakpoint = this.breakpoints.contains(&addr);
                        h_flex()
                            .h(px(22.))
                            .px_2()
                            .gap_2()
                            .items_center()
                            .when(is_match, |row| row.bg(match_bg))
                            .when(current, |row| row.bg(current_match_bg))
                            .when(executed == Some(line.addr), |row| row.bg(executed_bg))
                            // Click the gutter to set or clear a breakpoint.
                            .child(
                                div()
                                    .id(("breakpoint", usize::from(addr)))
                                    .size(px(16.))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |gutter| gutter.bg(dot_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_breakpoint(addr);
                                        cx.notify();
                                    }))
                                    .when(has_breakpoint, |gutter| {
                                        gutter.child(div().size(px(10.)).rounded_full().bg(dot))
                                    }),
                            )
                            .child(div().w(px(12.)).text_color(muted).child(if line.addr == next { "▶" } else { "" }))
                            .child(div().text_color(muted).child(format!("{:03X}", line.addr)))
                            .child(div().text_color(muted).child(format!("{:04X}", line.opcode)))
                            .child(div().child(line.text.clone()))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.list_scroll)
        .flex_1()
        .min_h_0()
        .font_family(mono)
        .text_sm();

        v_flex()
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(registers)
            .child(div().text_xs().text_color(muted).child(
                "Marked: registers the last instruction changed, and the last executed line. ▶ is the next instruction. Click a line's left edge to set or clear a breakpoint; Start runs to the next one.",
            ))
            .child({
                let found = if self.matches.is_empty() {
                    if self.search.read(cx).value().trim().is_empty() { String::new() } else { "No matches".into() }
                } else {
                    format!("{}/{}", self.match_pos.map_or(0, |pos| pos + 1), self.matches.len())
                };
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(div().flex_1().child(Input::new(&self.search)))
                    .child(div().min_w(px(64.)).text_sm().text_color(muted).child(found))
                    .child(
                        Button::new("emulator-find-prev")
                            .small()
                            .outline()
                            .label("Prev")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.goto_match(false);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("emulator-find-next")
                            .small()
                            .outline()
                            .label("Next")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.goto_match(true);
                                cx.notify();
                            })),
                    )
            })
            .when(!self.breakpoints.is_empty(), |view| {
                view.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().text_sm().child(format!("{} breakpoint(s)", self.breakpoints.len())))
                        .child(
                            Button::new("emulator-clear-breakpoints")
                                .small()
                                .outline()
                                .label("Clear all")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.breakpoints.clear();
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .border_1()
                    .border_color(border)
                    .rounded_md()
                    .child(list)
                    .child(Scrollbar::vertical(&self.list_scroll)),
            )
    }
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
                        if debug { "Start (runs to the next breakpoint)" } else { "Start" },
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
                    ))
                    .when(debug, |row| {
                        row.child(transport_button(
                            "emulator-step",
                            step_icon(),
                            "Step one instruction",
                            false,
                            transport == Transport::Playing,
                            cx.listener(|this, _, window, cx| {
                                this.step(cx);
                                this.focus_handle.focus(window, cx);
                                cx.notify();
                            }),
                        ))
                    }),
            )
            )
            .child(
                v_flex()
                    .w(px(if debug { 380. } else { 280. }))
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
                                    if this.debug {
                                        // Stepping needs a program that is not running away.
                                        if this.transport == Transport::Playing {
                                            this.toggle_pause(cx);
                                        }
                                        this.reveal_pc();
                                    }
                                    this.focus_handle.focus(window, cx);
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(if debug {
                        self.debug_view(cx).into_any_element()
                    } else {
                        pane.map_or_else(|| div().into_any_element(), |pane| pane.into_any_element())
                    }),
            )
    }
}
