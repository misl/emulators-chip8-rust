use crate::emulator::Chip8;

// 7xkk - ADD Vx, byte
// Set Vx = Vx + kk.
//
// Adds the value kk to the value of register Vx, then stores the result in Vx.
pub fn add_vx_byte(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let kk = (opcode & 0xFF) as u8;
    emulator.v[x] = emulator.v[x].wrapping_add(kk);
}

// 8xy4 - ADD Vx, Vy
// Set Vx = Vx + Vy, set VF = carry.
//
// The values of Vx and Vy are added together. If the result is greater than 8 bits (i.e., > 255,) VF is set to 1, otherwise 0. Only the lowest 8 bits of the result are kept, and stored in Vx.
pub fn add_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;

    let (new_vx, carry) = emulator.v[x].overflowing_add(emulator.v[y]);
    let new_vf = if carry { 1 } else { 0 };

    emulator.v[x] = new_vx;
    emulator.v[0xF] = new_vf;
}

// 8yx5 - SUB Vx, Vy
// Set Vx = Vx - Vy, set VF = NOT borrow.
//
// If Vx > Vy, then VF is set to 1, otherwise 0. Then Vy is subtracted from Vx, and the results stored in Vx.
pub fn sub_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;

    let (new_vx, borrow) = emulator.v[x].overflowing_sub(emulator.v[y]);
    let new_vf = if borrow { 0 } else { 1 };

    emulator.v[x] = new_vx;
    emulator.v[0xF] = new_vf;
}

// 8xy7 - SUBN Vx, Vy
// Set Vx = Vy - Vx, set VF = NOT borrow.
//
// If Vy > Vx, then VF is set to 1, otherwise 0. Then Vx is subtracted from Vy, and the results stored in Vx.
pub fn subn_vx_vy(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;

    let (new_vx, borrow) = emulator.v[y].overflowing_sub(emulator.v[x]);
    let new_vf = if borrow { 0 } else { 1 };

    emulator.v[x] = new_vx;
    emulator.v[0xF] = new_vf;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_vx_byte() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[0x3] = 0x10;

        // when
        super::add_vx_byte(&mut emulator, 0x7336 as u16);  // ADD V3, 0x36  -->  V3 = V3 + 0x36

        // then
        assert_eq!(emulator.v[0x3], 0x46 as u8);
    }

    #[test]
    fn add_vx_vy() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[0x2] = 0x11;
        emulator.v[0x7] = 0x4A;
        emulator.v[0xE] = 0xFF;

        // when
        super::add_vx_vy(&mut emulator, 0x8724 as u16);  // ADD V7, V2  -->  V7 = V7 + V2

        // then
        assert_eq!(emulator.v[0x7], 0x5B as u8);  // no carry
        assert_eq!(emulator.v[0xF], 0x0 as u8);  

        // when
        super::add_vx_vy(&mut emulator, 0x8E24 as u16);  // ADD VE, V2  -->  VE = VE + V2

        // then
        assert_eq!(emulator.v[0xE], 0x10 as u8);  // with carry
        assert_eq!(emulator.v[0xF], 0x1 as u8);  
    }

    #[test]
    fn sub_vx_vy() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[0x2] = 0x11;
        emulator.v[0x7] = 0x4A;
        emulator.v[0xE] = 0x00;

        // when
        super::sub_vx_vy(&mut emulator, 0x8725 as u16);  // SUB Vx, Vy  -->  V7 = V7 - V2  not borrow

        // then
        assert_eq!(emulator.v[0x7], 0x39 as u8); 
        assert_eq!(emulator.v[0xF], 0x1 as u8);  // not borrow

        // when
        super::sub_vx_vy(&mut emulator, 0x8E25 as u16);  // SUB Vx, Vy  -->  VE = VE - V2  borrow

        // then
        assert_eq!(emulator.v[0xE], 0xEF as u8); 
        assert_eq!(emulator.v[0xF], 0x0 as u8);  // with borrow
    }

    #[test]
    fn subn_vx_vy() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[0x2] = 0x11;
        emulator.v[0x7] = 0x0A;
        emulator.v[0xE] = 0x12;

        // when
        super::subn_vx_vy(&mut emulator, 0x8727 as u16);  // SUBN Vx, Vy  -->  V7 = V2 - V7  not borrow

        // then
        assert_eq!(emulator.v[0x7], 0x07 as u8); 
        assert_eq!(emulator.v[0xF], 0x1 as u8);  // not borrow

        // when
        super::subn_vx_vy(&mut emulator, 0x8E27 as u16);  // SUBN Vx, Vy  -->  VE = V2 - VE   borrow

        // then
        assert_eq!(emulator.v[0xE], 0xFF as u8); 
        assert_eq!(emulator.v[0xF], 0x0 as u8);  // with borrow
    }
}