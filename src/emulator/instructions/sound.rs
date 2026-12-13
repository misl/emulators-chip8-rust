use crate::emulator::Chip8;

// Fx18 - LD ST, Vx
// Set sound timer = Vx.
//
// ST is set equal to the value of Vx.
pub fn ld_st_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    emulator.st = emulator.v[x];
}

#[cfg(test)]
mod tests {
    use super::*;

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
}