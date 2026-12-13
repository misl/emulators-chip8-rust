use crate::emulator::Chip8;

// 3xkk - SE Vx, byte
// Skip next instruction if Vx = kk.

// The interpreter compares register Vx to kk, and if they are equal, increments the program counter by 2.
pub fn se_vx_byte(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let nn = (opcode & 0xFF) as u8;
    if emulator.v[x] == nn {
        emulator.pc += 2;
    }
}

// 5xy0 - SE Vx, Vy
// Skip next instruction if Vx = Vy.
//
// The interpreter compares register Vx to register Vy, and if they are equal, increments the program counter by 2.
pub fn se_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;
    if emulator.v[x] == emulator.v[y] {
        emulator.pc += 2;
    }
}

// 4xkk - SNE Vx, byte
// Skip next instruction if Vx != kk.
//
// The interpreter compares register Vx to kk, and if they are not equal, increments the program counter by 2.
pub fn sne_vx_byte(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let nn = (opcode & 0xFF) as u8;
    if emulator.v[x] != nn {
        emulator.pc += 2;
    }
}

// 9xy0 - SNE Vx, Vy
// Skip next instruction if Vx != Vy.
//
// The values of Vx and Vy are compared, and if they are not equal, the program counter is increased by 2.
pub fn sne_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;
    if emulator.v[x] != emulator.v[y] {
        emulator.pc += 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_vx_byte() {
       // given
        let mut emulator = Chip8::new();
        emulator.pc = 0x0206;
        emulator.v[0x8] = 0x22;

        // when
        super::se_vx_byte(&mut emulator, 0x3820 as u16);  // SE V8 0x20  -->  PC = PC

        // then
        assert_eq!(emulator.pc, 0x0206);

        // when
        super::se_vx_byte(&mut emulator, 0x3822 as u16);  // SE V8 0x22  -->  PC += 2

        // then
        assert_eq!(emulator.pc, 0x0208);
    }

    #[test]
    fn se_vx_vy() {
       // given
        let mut emulator = Chip8::new();
        emulator.pc = 0x0206;
        emulator.v[0x8] = 0x22;
        emulator.v[0x7] = 0xAA;

        // when
        super::se_vx_vy(&mut emulator, 0x5870 as u16);  // SE V8 V7  -->  PC = PC

        // then
        assert_eq!(emulator.pc, 0x0206);

        // when
        emulator.v[0x7] = emulator.v[0x8];
        super::se_vx_vy(&mut emulator, 0x5870 as u16);  // SE V8 V7  -->  PC += 2

        // then
        assert_eq!(emulator.pc, 0x0208);
    }

    #[test]
    fn sne_vx_byte() {
       // given
        let mut emulator = Chip8::new();
        emulator.pc = 0x0206;
        emulator.v[0x8] = 0x22;

        // when
        super::sne_vx_byte(&mut emulator, 0x4822 as u16);  // SNE V8 0x22  -->  PC = PC

        // then
        assert_eq!(emulator.pc, 0x0206);

        // when
        super::sne_vx_byte(&mut emulator, 0x4820 as u16);  // SNE V8 0x20  -->  PC += 2

        // then
        assert_eq!(emulator.pc, 0x0208);
    }

    #[test]
    fn sne_vx_vy() {
       // given
        let mut emulator = Chip8::new();
        emulator.pc = 0x0206;
        emulator.v[0x8] = 0x22;
        emulator.v[0x7] = emulator.v[0x8];

        // when
        super::sne_vx_vy(&mut emulator, 0x9870 as u16);  // SNE V8 V7  -->  PC = PC

        // then
        assert_eq!(emulator.pc, 0x0206);

        // when
        emulator.v[0x7] = 0xAA;
        super::sne_vx_vy(&mut emulator, 0x9870 as u16);  // SNE V8 V7  -->  PC += 2

        // then
        assert_eq!(emulator.pc, 0x0208);
    }
}