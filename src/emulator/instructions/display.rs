use crate::emulator::Chip8;

// 00E0 - CLS
// Clear the display.
pub fn cls(emulator: &mut Chip8, _opcode: u16) {
    emulator.display.cls();
}

// Dxyn - DRW Vx, Vy, nibble
// Display n-byte sprite starting at memory location I at (Vx, Vy), set VF = collision.
//
// The interpreter reads n bytes from memory, starting at the address stored 
// in I. These bytes are then displayed as sprites on screen at coordinates 
// (Vx, Vy). Sprites are XORed onto the existing screen. If this causes any 
// pixels to be erased, VF is set to 1, otherwise it is set to 0. If the sprite
// is positioned so part of it is outside the coordinates of the display, it 
// wraps around to the opposite side of the screen. See instruction 8xy3 for 
// more information on XOR, and section 2.4, Display, for more information on 
// the Chip-8 screen and sprites.
pub fn drw_vx_vy_nibble(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let y = ((opcode & 0x00F0) >> 4) as usize;

    let width = emulator.display.width;
    let height = emulator.display.height;
    let mut screen = emulator.display.screen;

    // Get the (x, y) coords for our sprite
    let x_coord = emulator.v[x] as u16;
    let y_coord = emulator.v[y] as u16;
    // The last digit determines how many rows high our sprite is
    let num_rows = opcode & 0x000F;

    // Keep track if any pixels were flipped
    let mut flipped = false;
    // Iterate over each row of our sprite
    for y_line in 0..num_rows {
        // Determine which memory address our row's data is stored
        let addr = emulator.i + y_line as u16;
        let pixels = emulator.ram[addr as usize];
        // Iterate over each column in our row
        for x_line in 0..8 {
            // Use a mask to fetch current pixel's bit. Only flip if a 1
            if (pixels & (0b1000_0000 >> x_line)) != 0 {
                // Sprites should wrap around screen, so apply modulo
                let x = (x_coord + x_line) as usize % width;
                let y = (y_coord + y_line) as usize % height;

                // Check if we're about to flip the pixel and set
                flipped |= screen[x][y];
                screen[x][y] ^= true;
            }
        }
    }
    emulator.display.screen = screen;
    // Populate VF register
    if flipped {
        emulator.v[0xF] = 1;
    } else {
        emulator.v[0xF] = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cls() {
        // given
        let mut emulator = Chip8::new();
        for x in 0..emulator.display.width-1 {
            for y in 0..emulator.display.height-1 {
                emulator.display.screen[x][y] = true;
            }
        }

        // when
        super::cls(&mut emulator, 0x00E0 as u16);  // CLS  -->  clear display

        // then
        for x in 0..emulator.display.width-1 {
            for y in 0..emulator.display.height-1 {
                assert_eq!(emulator.display.screen[x][y], false);
            }
        }
    }

    #[test]
    fn drw_vx_vy_nibble() {
        // given
        // let mut emulator = Chip8::new();

        // when
        // super::drw_vx_vy_nibble(&mut emulator, 0xDxyn as u16);  // DRW Vx, Vy, nibble

        // then
        // assert_eq!(emulator.display.data[i], false);
    }
}