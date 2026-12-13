use chip8::emulator::Chip8;

#[test]
fn ibm_logo_draws_pixels() {
    let mut emu = Chip8::new();
    emu.load(include_bytes!("../roms/IBM_LOGO"));
    for _ in 0..200 {
        emu.tick();
    }
    let lit = emu.display.screen.iter().flatten().filter(|p| **p).count();
    for y in 0..emu.display.height {
        let row: String = (0..emu.display.width)
            .map(|x| if emu.display.screen[x][y] { '#' } else { '.' })
            .collect();
        println!("{row}");
    }
    assert!(lit > 0, "no pixels lit, pc={:#x}", emu.pc);
}
