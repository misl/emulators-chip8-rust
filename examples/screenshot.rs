//! Writes `<name>.png` into every `roms/chip8/<name>/` folder: the screen
//! after the ROM has run for a while with no keys pressed.
//!
//!     cargo run --example screenshot [seconds]

use std::fs;
use std::path::Path;

use chip8::emulator::Chip8;
use image::{Rgb, RgbImage};

const CELL: u32 = 8;
const TICKS_PER_FRAME: usize = 10;
const MAX_SECONDS: usize = 60;
const SETTLE_SECONDS: usize = 2;
const LIT: Rgb<u8> = Rgb([0xe8, 0xe8, 0xe8]);
const DARK: Rgb<u8> = Rgb([0x10, 0x14, 0x18]);

fn lit_pixels(emulator: &Chip8) -> usize {
    emulator
        .display
        .screen
        .iter()
        .map(|column| column.iter().filter(|on| **on).count())
        .sum()
}

fn main() {
    let seconds: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/chip8");
    let mut dirs: Vec<_> = fs::read_dir(&root)
        .expect("roms/chip8")
        .flatten()
        .filter(|e| e.path().is_dir())
        .collect();
    dirs.sort_by_key(|e| e.file_name());

    for dir in dirs {
        let name = dir.file_name().to_string_lossy().to_string();
        let rom = fs::read(dir.path().join(format!("{name}.ch8"))).expect("ROM file");
        let mut emulator = Chip8::new();
        emulator.load(&rom);
        // Sprites are drawn with XOR, so a single frame can catch them erased.
        // Keep the fullest frame seen, and stop once nothing fuller has shown
        // up for SETTLE_SECONDS (but not before `seconds`, nor after MAX_SECONDS).
        let mut best = (0, emulator.display);
        let mut last_improved = 0;
        for frame in 0..MAX_SECONDS * 60 {
            for _ in 0..TICKS_PER_FRAME {
                emulator.tick();
            }
            emulator.tick_timers();
            let lit = lit_pixels(&emulator);
            if lit > best.0 {
                best = (lit, emulator.display);
                last_improved = frame;
            }
            if best.0 > 0 && frame + 1 >= seconds * 60 && frame - last_improved >= SETTLE_SECONDS * 60 {
                break;
            }
        }
        let lit = best.0;
        let display = best.1;
        let mut img = RgbImage::from_pixel(display.width as u32 * CELL, display.height as u32 * CELL, DARK);
        for (x, column) in display.screen.iter().enumerate() {
            for (y, on) in column.iter().enumerate() {
                if *on {
                    for dx in 0..CELL {
                        for dy in 0..CELL {
                            img.put_pixel(x as u32 * CELL + dx, y as u32 * CELL + dy, LIT);
                        }
                    }
                }
            }
        }
        img.save(dir.path().join(format!("{name}.png"))).expect("write png");
        println!("{name}: {lit} pixels lit");
    }
}
