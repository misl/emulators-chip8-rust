use chip8::emulator::Chip8;

#[test]
fn ibm_logo_draws_pixels() {
    let mut emu = Chip8::new();
    emu.load(include_bytes!("../roms/chip8/ibm-logo/ibm-logo.ch8"));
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

#[test]
fn sound_timer_drives_beeper() {
    use chip8::emulator::Chip8;

    let mut emulator = Chip8::new();
    // V0 = 2; LD ST, V0
    emulator.load(&[0x60, 0x02, 0xF0, 0x18]);
    assert!(!emulator.beeper.is_on());

    emulator.tick();
    emulator.tick();
    assert!(emulator.beeper.is_on());

    emulator.tick_timers();
    assert!(emulator.beeper.is_on());
    emulator.tick_timers();
    assert!(!emulator.beeper.is_on());
}
