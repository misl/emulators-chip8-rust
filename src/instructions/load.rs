use crate::emulator::Chip8;

// 6xkk - LD Vx, byte
// Set Vx = kk.
//
// The interpreter puts the value kk into register Vx.
pub fn ld_vx_byte(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let kk = (opcode & 0xFF) as u8;
    emulator.v[x] = kk;
}

// 8xy0 - LD Vx, Vy
// Set Vx = Vy.
//
// Stores the value of register Vy in register Vx.
pub fn ld_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;
    emulator.v[x] = emulator.v[y];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ld_vx_byte() {
        // given
        let mut emulator = Chip8::new();

        // when
        super::ld_vx_byte(&mut emulator, 0x6531 as u16);  // LD V5, 0x31  -->  V5 = 0x31

        // then
        assert_eq!(emulator.v[0x5], 0x31 as u8);
    }

    #[test]
    fn ld_vx_vy() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[0x3] = 0xAA;

        // when
        super::ld_vx_vy(&mut emulator, 0x8530 as u16);  // LD V5, V3  -->  V5 = 0x31

        // then
        assert_eq!(emulator.v[0x5], emulator.v[0x3]);
    }
}