# RomRunR

RomRunR is a [CHIP-8](https://en.wikipedia.org/wiki/CHIP-8) emulator written in Rust, with a [GPUI](https://www.gpui.rs/) front end: a gallery of ROMs, a screen with start, pause, stop and rewind controls, and a debug view with a disassembler, registers, breakpoints and single-stepping. CHIP-8 is a simple virtual machine from the 1970s used to run small games such as Pong and Breakout.

## Prerequisites

- The [Rust toolchain](https://rustup.rs/) (edition 2024, nightly).
- On Linux, the usual GPUI system libraries (Wayland/X11, Vulkan or OpenGL, ALSA/PulseAudio for sound). Under WSL2 use software rendering: `LIBGL_ALWAYS_SOFTWARE=1`.

## Usage

```sh
cargo run --release
```

The app opens on the **Gallery**. Pick a ROM to open it in the emulator, then use the transport buttons under the screen (rewind, start, pause, stop). The toolbar on the right toggles sound and debug mode; leaving the emulator page pauses the ROM.

In debug mode the right pane shows the registers (values changed by the last instruction are highlighted) and the disassembled ROM. You can step one instruction at a time, set breakpoints in the gutter and run to the next one, and search for a mnemonic.

Some ROMs are included in [roms/chip8/](roms/chip8): 15 Puzzle, Blinky, Breakout, Floppy Bird, IBM Logo, Maze, Merlin, Missile, Pong, Tank and Tic-Tac-Toe. Any standard CHIP-8 ROM should work.

Each ROM has its own folder, `roms/<system>/<name>/`, with three files:

- `<name>.ch8`: the ROM.
- `<name>.yaml`: its details: `name`, `description`, `author`, `year`, `url` (where it was published), `controls` (extra keyboard bindings, each with a keypad `pad`, a `key` and an `action`) and `notes`.
- `<name>.png`: a picture of the ROM running. `cargo run --example screenshot` regenerates them.

The folder is embedded in the program, so adding a ROM means adding a folder and rebuilding.

## Controls

The original 16-key hex keypad is mapped onto the left side of a QWERTY keyboard:

```
CHIP-8 keypad      Keyboard
1 2 3 C            1 2 3 4
4 5 6 D            Q W E R
7 8 9 E            A S D F
A 0 B F            Z X C V
```

Which keys a game uses differs per ROM; try the keys above to find out.

## Project layout

- [src/emulator/](src/emulator): the CHIP-8 engine (CPU, memory, display, instructions, timers, beeper trait, disassembler)
- [src/features/pages/](src/features/pages): the gallery, emulator and about pages, ROM loading and the audio beeper
- [src/shell/](src/shell): window shell (title bar, status bar, navigation)
- [roms/](roms): bundled ROMs, one folder per ROM
- `TICKS_PER_FRAME` (default 10) in [the emulator page](src/features/pages/emulator/mod.rs) sets how many instructions run per 60 Hz frame; the timers tick at 60 Hz.

Settings are stored in `~/.config/mod-runr/` and logs in `~/.local/share/mod-runr/` on Linux.

## License

Licensed under the [Apache License, Version 2.0](LICENSE).

The bundled ROMs in [roms/](roms) are third-party works and are not covered by
this license. The application shell is generated with create-gpui-starter (MIT); see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
