use crate::emulator::Chip8;

// Ex9E - SKP Vx
// Skip next instruction if key with the value of Vx is pressed.
//
// Checks the keyboard, and if the key corresponding to the value of Vx is currently in the down position, PC is increased by 2.
pub fn skp_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let vx = emulator.v[x];
    let key = emulator.keys[vx as usize];
    if key {
        emulator.pc += 2;
    }
}

// ExA1 - SKNP Vx
// Skip next instruction if key with the value of Vx is not pressed.
//
// Checks the keyboard, and if the key corresponding to the value of Vx is currently in the up position, PC is increased by 2.
pub fn sknp_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let vx = emulator.v[x];
    let key = emulator.keys[vx as usize];
    if !key {
        emulator.pc += 2;
    }
}

// Fx0A - LD Vx, K
// Wait for a key press, store the value of the key in Vx.
//
// All execution stops until a key is pressed, then the value of that key is stored in Vx.
pub fn ld_vx_k(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let mut pressed = false;
    for i in 0..emulator.keys.len() {
        if emulator.keys[i] {
            emulator.v[x] = i as u8;
            pressed = true;
            break;
        }
    }

    if !pressed {
        // Redo opcode
        emulator.pc -= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skp_vx() {
        // given
        let mut emulator = Chip8::new();
        emulator.pc = 0x0200;
        emulator.v[0x4] = 0x7;
        emulator.v[0x5] = 0x8;
        emulator.keys[0x7] = true;

        // when
        super::skp_vx(&mut emulator, 0xE49E as u16);  // SKP V4  -->  PC += 2

        // then
        assert_eq!(emulator.pc, 0x0202);

        // when
        super::skp_vx(&mut emulator, 0xE59E as u16);  // SKP V5  -->  PC = PC

        // then
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn sknp_vx() {
        // given
        let mut emulator = Chip8::new();
        emulator.pc = 0x0200;
        emulator.v[0x4] = 0x7;
        emulator.v[0x5] = 0x8;
        emulator.keys[0x7] = true;

        // when
        super::sknp_vx(&mut emulator, 0xE4A1 as u16);  // SKNP V4  -->  PC = PC

        // then
        assert_eq!(emulator.pc, 0x0200);

        // when
        super::sknp_vx(&mut emulator, 0xE5A1 as u16);  // SKNP V5  -->  PC += 2

        // then
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn ld_vx_k() {
        // given
        let mut emulator = Chip8::new();
        emulator.pc = 0x0208;
        emulator.v[0x4] = 0x1;
 
        // when
        super::ld_vx_k(&mut emulator, 0xF40A as u16);  // LD V4, K  -->  PC -= 2  no press

        // then
        assert_eq!(emulator.pc, 0x0206);

        // given
        emulator.keys[0x7] = true;

        // when
        super::ld_vx_k(&mut emulator, 0xF40A as u16);  // LD V4, K  -->  PC = PC  press

        // then
        assert_eq!(emulator.pc, 0x0206);
    }
}