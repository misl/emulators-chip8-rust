use crate::emulator::Chip8;

// Fx18 - LD ST, Vx
// Set sound timer = Vx.
//
// ST is set equal to the value of Vx. The beeper is on while ST is above zero.
pub fn ld_st_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    emulator.st = emulator.v[x];
    let should_beep = emulator.st > 0;
    if should_beep && !emulator.beeper.is_on() {
        emulator.beeper.turn_on();
    } else if !should_beep && emulator.beeper.is_on() {
        emulator.beeper.turn_off();
    }
}

// Decrement the sound timer.
//
// Called at 60 Hz, not by an opcode. ST counts down to zero and stays there.
// The beeper is turned off when it reaches zero.
pub fn dec_st(emulator: &mut Chip8) {
    if emulator.st > 0 {
        emulator.st -= 1;
        if emulator.st == 0 && emulator.beeper.is_on() {
            emulator.beeper.turn_off();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulator::beeper::Beeper;

    #[test]
    fn ld_st_vx() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[9] = 0xF;

        // when
        super::ld_st_vx(&mut emulator, 0xF918 as u16);  // LD ST, V9  -->  ST = V9

        // then
        assert_eq!(emulator.st, emulator.v[9]);
    }

    #[test]
    fn ld_st_vx_turns_beeper_on() {
        let mut emulator = Chip8::new();
        emulator.v[1] = 2;

        super::ld_st_vx(&mut emulator, 0xF118);

        assert!(emulator.beeper.is_on());
    }

    #[test]
    fn ld_st_vx_zero_turns_beeper_off() {
        let mut emulator = Chip8::new();
        emulator.beeper.turn_on();
        emulator.v[1] = 0;

        super::ld_st_vx(&mut emulator, 0xF118);

        assert!(!emulator.beeper.is_on());
    }

    #[test]
    fn timer_expiry_turns_beeper_off() {
        let mut emulator = Chip8::new();
        emulator.v[1] = 2;
        super::ld_st_vx(&mut emulator, 0xF118);

        super::dec_st(&mut emulator);
        assert!(emulator.beeper.is_on());
        super::dec_st(&mut emulator);
        assert!(!emulator.beeper.is_on());
        super::dec_st(&mut emulator);
        assert_eq!(emulator.st, 0);
    }
}
