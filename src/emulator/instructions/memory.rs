use crate::emulator::Chip8;

// Annn - LD I, addr
// Set I = nnn.
//
// The value of register I is set to nnn.
pub fn ld_i_addr(emulator: &mut Chip8, opcode: u16) {
    let nnn = opcode & 0xFFF;
    emulator.i = nnn;
}

// Fx1E - ADD I, Vx
// Set I = I + Vx.
//
// The values of I and Vx are added, and the results are stored in I.
pub fn add_i_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let vx = emulator.v[x] as u16;
    emulator.i = emulator.i.wrapping_add(vx);
}

// Fx29 - LD F, Vx
// Set I = location of sprite for digit Vx.
//
// The value of I is set to the location for the hexadecimal sprite corresponding to the value of Vx. See section 2.4, Display, for more information on the Chip-8 hexadecimal font.
pub fn ld_f_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let c = emulator.v[x] as u16;
    emulator.i = c * 5;
}

// Fx33 - LD B, Vx
// Store BCD representation of Vx in memory locations I, I+1, and I+2.
//
// The interpreter takes the decimal value of Vx, and places the hundreds digit in memory at location in I, the tens digit at location I+1, and the ones digit at location I+2.
pub fn ld_b_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let vx = emulator.v[x] as f32;

    // Fetch the hundreds digit by dividing by 100 and tossing the decimal
    let hundreds = (vx / 100.0).floor() as u8;
    // Fetch the tens digit by dividing by 10, tossing the ones digit and the decimal
    let tens = ((vx / 10.0) % 10.0).floor() as u8;
    // Fetch the ones digit by tossing the hundreds and the tens
    let ones = (vx % 10.0) as u8;

    emulator.ram[emulator.i as usize] = hundreds;
    emulator.ram[(emulator.i + 1) as usize] = tens;
    emulator.ram[(emulator.i + 2) as usize] = ones;
}

// Fx55 - LD [I], Vx
// Store registers V0 through Vx in memory starting at location I.
//
// The interpreter copies the values of registers V0 through Vx into memory, starting at the address in I.
pub fn ld_i_vx(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let i = emulator.i as usize;
    for idx in 0..=x {
        emulator.ram[i + idx] = emulator.v[idx];
    }
}

// Fx65 - LD Vx, [I]
// Read registers V0 through Vx from memory starting at location I.
//
// The interpreter reads values from memory starting at location I into registers V0 through Vx.
pub fn ld_vx_i(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let i = emulator.i as usize;
    for idx in 0..=x {
        emulator.v[idx] = emulator.ram[i + idx];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ld_i_addr() {
        // given
        let mut emulator = Chip8::new();

        // when
        super::ld_i_addr(&mut emulator, 0xA300 as u16);  // LD I, 0x300  -->  I = 0x300

        // then
        assert_eq!(emulator.i, 0x300 as u16);
    }

    #[test]
    fn add_i_vx() {
        // given
        let mut emulator = Chip8::new();
        emulator.i = 0x1;
        emulator.v[6] = 0x3;

        // when
        super::add_i_vx(&mut emulator, 0xF61E as u16);  // ADD I, V6  -->  I = I + 0x3

        // then
        assert_eq!(emulator.i, 0x4 as u16);
    }

    #[test]
    fn ld_f_vx() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[6] = 0x3;

        // when
        super::ld_f_vx(&mut emulator, 0xF629 as u16);  // LD F, V6  -->  I = Index of font for 0x3

        // then
        assert_eq!(emulator.i, 5 * (0x3 as u16));  // 5 bytes per font
    }

    #[test]
    fn ld_b_vx() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[9] = 0xFF;  // = 255 (decimal)
        emulator.i = 0x0500;

        // when
        super::ld_b_vx(&mut emulator, 0xF933 as u16);  // LD B, V9  -->  [I] = 2, [I+1] = 5 and [I+2] = 5

        // then
        assert_eq!(emulator.ram[(emulator.i)   as usize], 2);  
        assert_eq!(emulator.ram[(emulator.i+1) as usize], 5);  
        assert_eq!(emulator.ram[(emulator.i+2) as usize], 5);  
    }

    #[test]
    fn ld_i_vx() {
        // given
        let mut emulator = Chip8::new();
        for cntr in 0..emulator.v.len() {
            emulator.v[cntr] = cntr as u8;  
        }
        emulator.i = 0x0600;

        // when
        super::ld_i_vx(&mut emulator, 0xFF55 as u16);  // LD [I], VF  -->  [I] = V0, [I+1] = V1 ...

        // then
        for cntr in 0..emulator.v.len() as u16 {
            assert_eq!(emulator.ram[(emulator.i + cntr) as usize], cntr as u8);  
        }
    }

    #[test]
    fn ld_vx_i() {
        // given
        let mut emulator = Chip8::new();
        emulator.i = 0x0600;
        for cntr in 0..emulator.v.len() as u16 {
            emulator.ram[(emulator.i + cntr) as usize] = cntr as u8;  
        }

        // when
        super::ld_vx_i(&mut emulator, 0xFF65 as u16);  // LD Vx, [I]  -->  V0 = [I], V1 = [I+1] ...

        // then
        for cntr in 0..emulator.v.len() {
            assert_eq!(emulator.v[cntr], cntr as u8);
        }
    }
}