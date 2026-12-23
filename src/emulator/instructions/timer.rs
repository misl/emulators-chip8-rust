use crate::emulator::Chip8;

// Fx07 - LD Vx, DT
// Set Vx = delay timer value.
//
// The value of DT is placed into Vx. (VX = DT)
pub fn ld_vx_dt(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    emulator.v[x] = emulator.dt;
}

// Fx15 - LD DT, Vx
// Set delay timer = Vx.
//
// DT is set equal to the value of Vx. (DT = VX)
pub fn ld_dt_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    emulator.dt = emulator.v[x];
}

// Decrement the delay timer.
//
// Called at 60 Hz, not by an opcode. DT counts down to zero and stays there.
pub fn dec_dt(emulator: &mut Chip8) {
    emulator.dt = emulator.dt.saturating_sub(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ld_vx_dt() {
        // given
        let mut emulator = Chip8::new();
        emulator.dt = 0x8;

        // when
        super::ld_vx_dt(&mut emulator, 0xF107 as u16);  // LD V1, DT  -->  V1 = DT

        // then
        assert_eq!(emulator.dt, emulator.v[1]);
    }

    #[test]
    fn ld_dt_vx() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[4] = 0x5;

        // when
        super::ld_dt_vx(&mut emulator, 0xF415 as u16);  // LD DT, V4  -->  DT = V4

        // then
        assert_eq!(emulator.v[4], emulator.dt);
    }

    #[test]
    fn dec_dt() {
        let mut emulator = Chip8::new();
        emulator.dt = 2;

        super::dec_dt(&mut emulator);
        assert_eq!(emulator.dt, 1);
        super::dec_dt(&mut emulator);
        super::dec_dt(&mut emulator);
        assert_eq!(emulator.dt, 0);
    }
}
