use crate::emulator::Chip8;

// 8xy1 - OR Vx, Vy
// Set Vx = Vx OR Vy.
//
// Performs a bitwise OR on the values of Vx and Vy, then stores the result 
// in Vx. A bitwise OR compares the corrseponding bits from two values, and 
// if either bit is 1, then the same bit in the result is also 1. Otherwise, 
// it is 0.
pub fn or_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;
    emulator.v[x] |= emulator.v[y];
}

// 8xy2 - AND Vx, Vy
// Set Vx = Vx AND Vy.
//
// Performs a bitwise AND on the values of Vx and Vy, then stores the result 
// in Vx. A bitwise AND compares the corrseponding bits from two values, and 
// if both bits are 1, then the same bit in the result is also 1. Otherwise, 
// it is 0.
pub fn and_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;
    emulator.v[x] &= emulator.v[y];
}

// 8xy3 - XOR Vx, Vy
// Set Vx = Vx XOR Vy.
//
// Performs a bitwise exclusive OR on the values of Vx and Vy, then stores 
// the result in Vx. An exclusive OR compares the corrseponding bits from two
// values, and if the bits are not both the same, then the corresponding bit
// in the result is set to 1. Otherwise, it is 0.
pub fn xor_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;
    emulator.v[x] ^= emulator.v[y];
}

// 8xy6 - SHR Vx {, Vy}
// Set Vx = Vx SHR 1.
//
// If the least-significant bit of Vx is 1, then VF is set to 1, otherwise 0. Then Vx is divided by 2.
pub fn shr_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let lsb = emulator.v[x] & 1;
    emulator.v[x] >>= 1;
    emulator.v[0xF] = lsb;
}

// 8xyE - SHL Vx {, Vy}
// Set Vx = Vx SHL 1.
//
// If the most-significant bit of Vx is 1, then VF is set to 1, otherwise to 0. Then Vx is multiplied by 2.
pub fn shl_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let msb = (emulator.v[x] >> 7) & 1;
    emulator.v[x] <<= 1;
    emulator.v[0xF] = msb;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn or_vx_vy() {
       // given
        let mut emulator = Chip8::new();
        emulator.v[0x1] = 0b1010_0110;
        emulator.v[0x2] = 0b0101_1110;

        // when
        super::or_vx_vy(&mut emulator, 0x8121 as u16);  // OR V1, V2  -->  Vx = Vx OR Vy

        // then
        assert_eq!(emulator.v[0x1], 0b1111_1110);
    }

    #[test]
    fn and_vx_vy() {
       // given
        let mut emulator = Chip8::new();
        emulator.v[0x1] = 0b1010_0110;
        emulator.v[0x2] = 0b0101_1110;

        // when
        super::and_vx_vy(&mut emulator, 0x8122 as u16);  // AND V1, V2  -->  Vx = Vx AND Vy

        // then
        assert_eq!(emulator.v[0x1], 0b0000_0110);
    }

    #[test]
    fn xor_vx_vy() {
       // given
        let mut emulator = Chip8::new();
        emulator.v[0x1] = 0b1010_0110;
        emulator.v[0x2] = 0b0101_1110;

        // when
        super::xor_vx_vy(&mut emulator, 0x8123 as u16);  // Xor V1, V2  -->  Vx = Vx XOR Vy

        // then
        assert_eq!(emulator.v[0x1], 0b1111_1000);
    }

    #[test]
    fn shr_vx() {
       // given
        let mut emulator = Chip8::new();
        emulator.v[0x1] = 0b1010_0110;
        emulator.v[0xF] = 0x2;

        // when
        super::shr_vx(&mut emulator, 0x8126 as u16);  // SHR V1  -->  V1 = V1 SHR 1

        // then
        assert_eq!(emulator.v[0x1], 0b0101_0011);
        assert_eq!(emulator.v[0xF], 0x0);

        // when
        super::shr_vx(&mut emulator, 0x8126 as u16);  // SHR V1  -->  V1 = V1 SHR 1

        // then
        assert_eq!(emulator.v[0x1], 0b0010_1001);
        assert_eq!(emulator.v[0xF], 0x1);
    }

    #[test]
    fn shl_vx() {
       // given
        let mut emulator = Chip8::new();
        emulator.v[0x1] = 0b1010_0110;
        emulator.v[0xF] = 0x2;

        // when
        super::shl_vx(&mut emulator, 0x8126 as u16);  // SHL V1  -->  V1 = V1 SHL 1

        // then
        assert_eq!(emulator.v[0x1], 0b0100_1100);
        assert_eq!(emulator.v[0xF], 0x1);

        // when
        super::shl_vx(&mut emulator, 0x812E as u16);  // SHL V1  -->  V1 = V1 SHL 1

        // then
        assert_eq!(emulator.v[0x1], 0b1001_1000);
        assert_eq!(emulator.v[0xF], 0x0);
    }
}