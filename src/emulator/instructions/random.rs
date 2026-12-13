use crate::emulator::Chip8;

use rand::Rng;

// Cxkk - RND Vx, byte
// Set Vx = random byte AND kk.
//
// The interpreter generates a random number from 0 to 255, which is then ANDed with the value kk. The results are stored in Vx. See instruction 8xy2 for more information on AND.
pub fn rnd_vx_byte(emulator: &mut Chip8, opcode: u16) {
    let x = ((opcode & 0x0F00) >> 8) as usize;
    let nn = (opcode & 0xFF) as u8;
    let rng: u8 = rand::thread_rng().r#gen();
    emulator.v[x] = rng & nn;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rnd_vx_byte() {
        // given
        let mut emulator = Chip8::new();
        emulator.v[3] = 0xFF;

        // when
        super::rnd_vx_byte(&mut emulator, 0xC30F as u16);  // RND V3, 0x0F  -->  V3 = (random number) AND 0x0F

        // then
        assert_ne!(emulator.v[3], 0xFF as u8);
        assert_eq!(emulator.v[3] >> 4, 0x0 as u8);
    }
}