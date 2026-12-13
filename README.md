# CHIP-8 Emulator (Rust)

A [CHIP-8](https://en.wikipedia.org/wiki/CHIP-8) interpreter written in Rust, using [SDL2](https://www.libsdl.org/) for window, rendering and keyboard input. CHIP-8 is a simple virtual machine from the 1970s used to run small games such as Pong and Breakout.

## Prerequisites

- [Rust toolchain](https://rustup.rs/) (edition 2021)
- SDL2 development libraries, required by the `sdl2` crate:
  - Debian/Ubuntu: `sudo apt install libsdl2-dev`
  - Fedora: `sudo dnf install SDL2-devel`
  - macOS: `brew install sdl2`
  - Windows: see the [rust-sdl2 instructions](https://github.com/Rust-SDL2/rust-sdl2#windows-msvc)

## Usage

Pass the path to a ROM as the only argument:

```sh
cargo run --release -- roms/PONG
```

Press `Esc` or close the window to quit.

Some ROMs are included in [roms/](roms): `15PUZZLE`, `BLINKY`, `Breakout`, `Floppy Bird`, `IBM_LOGO`, `MAZE`, `PONG`, `TANK` and `TICTAC`. Any standard CHIP-8 ROM should work.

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

## Configuration

Two constants at the top of [src/main.rs](src/main.rs) can be changed:

- `SCALE` (default `15`): pixels per CHIP-8 pixel. The display is 64×32, so the window is 960×480.
- `TICKS_PER_FRAME` (default `10`): CPU instructions executed per frame. Raise it to speed up a game, lower it to slow it down.

## Project layout

- [src/main.rs](src/main.rs): SDL setup, event loop, rendering and key mapping
- [src/emulator.rs](src/emulator.rs): CPU state, memory, fetch/decode/execute loop and timers
- [src/display.rs](src/display.rs): 64×32 monochrome frame buffer
- [src/instructions/](src/instructions): opcode implementations, grouped by category
- [roms/](roms): sample ROMs

## License

Dual licensed:

- **Noncommercial use:** [PolyForm Noncommercial License 1.0.0](LICENSE).
- **Commercial use:** requires a separate license; see [LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md).

The bundled ROMs in [roms/](roms) are third-party works and are not covered by
these licenses. The application shell is generated from gpui-starter (MIT); see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
