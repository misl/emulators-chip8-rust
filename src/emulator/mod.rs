pub mod beeper;
pub mod disassembler;
pub mod display;
pub mod instructions;

use crate::emulator::instructions::display as display_ops;
use crate::emulator::instructions::flow;
use crate::emulator::instructions::condition;
use crate::emulator::instructions::load;
use crate::emulator::instructions::math;
use crate::emulator::instructions::bit_operation;
use crate::emulator::instructions::random;
use crate::emulator::instructions::keyboard;
use crate::emulator::instructions::timer;
use crate::emulator::instructions::sound;
use crate::emulator::instructions::memory;

use crate::emulator::beeper::{Beeper, SilentBeeper};
use crate::emulator::display::Display;
// use instructions;

const NUM_REGISTERS: usize = 16;
const MEMORY_SIZE: usize = 0x1000;
const STACK_SIZE: usize = 16;
const NUM_KEYS: usize = 16;

const FONTSET_SIZE: usize = 80;
/// Where programs are loaded.
pub const PROG_ADDR: u16 = 0x200;

const FONTSET: [u8; FONTSET_SIZE] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
    0x20, 0x60, 0x20, 0x20, 0x70, // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
    0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
    0x90, 0x90, 0xF0, 0x10, 0x10, // 4
    0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
    0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
    0xF0, 0x10, 0x20, 0x40, 0x40, // 7
    0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
    0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
    0xF0, 0x90, 0xF0, 0x90, 0x90, // A
    0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
    0xF0, 0x80, 0x80, 0x80, 0xF0, // C
    0xE0, 0x90, 0x90, 0x90, 0xE0, // D
    0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
    0xF0, 0x80, 0xF0, 0x80, 0x80  // F
];

pub struct Chip8 {
    pub v: [u8; NUM_REGISTERS],                         // V0-Vf registers
    pub i: u16,                                         // I register
    pub dt: u8,                                         // Deloay timer
    pub st: u8,                                         // Sound timer
    pub pc: u16,                                        // Program counter
    pub sp: u16,                                        // Stack pointer
    pub ram: [u8; MEMORY_SIZE],                         // Memory for the CPU
    pub stack: [u16; STACK_SIZE],                       // Call stack
    pub display: Display,
    pub keys: [bool; NUM_KEYS],                         // keys with pressed state
    pub beeper: Box<dyn Beeper>,                        // On while the sound timer runs
}

// See http://devernay.free.fr/hacks/chip8/C8TECH10.HTM#0.0
//  
// opcode - instruction
// ====================
// 00E0   - CLS
// 00EE   - RET
// 0nnn   - SYS addr
// 1nnn   - JP addr
// 2nnn   - CALL addr
// 3xkk   - SE Vx, byte
// 4xkk   - SNE Vx, byte
// 5xy0   - SE Vx, Vy
// 6xkk   - LD Vx, byte
// 7xkk   - ADD Vx, byte
// 8xy0   - LD Vx, Vy
// 8xy1   - OR Vx, Vy
// 8xy2   - AND Vx, Vy
// 8xy3   - XOR Vx, Vy
// 8xy4   - ADD Vx, Vy
// 8xy5   - SUB Vx, Vy
// 8xy6   - SHR Vx {, Vy}
// 8xy7   - SUBN Vx, Vy
// 8xyE   - SHL Vx {, Vy}
// 9xy0   - SNE Vx, Vy
// Annn   - LD I, addr
// Bnnn   - JP V0, addr
// Cxkk   - RND Vx, byte
// Dxyn   - DRW Vx, Vy, nibble
// Ex9E   - SKP Vx
// ExA1   - SKNP Vx
// Fx07   - LD Vx, DT
// Fx0A   - LD Vx, K
// Fx15   - LD DT, Vx
// Fx18   - LD ST, Vx
// Fx1E   - ADD I, Vx
// Fx29   - LD F, Vx
// Fx33   - LD B, Vx
// Fx55   - LD [I], Vx
// Fx65   - LD Vx, [I]
impl Chip8 {
    pub fn new() -> Self {
        Self::with_beeper(Box::new(SilentBeeper::default()))
    }

    pub fn with_beeper(beeper: Box<dyn Beeper>) -> Self {
        let mut emulator = Self {
            v: [0; NUM_REGISTERS],
            i: 0,
            dt: 0,
            st: 0,
            pc: PROG_ADDR,
            sp: 0,
            ram: [0; MEMORY_SIZE],
            stack: [0; STACK_SIZE],
            display: Display::new(),
            keys: [false; NUM_KEYS],
            beeper,
        };

        emulator.ram[..FONTSET_SIZE].copy_from_slice(&FONTSET);

        emulator
    }

    pub fn reset(&mut self) {
        self.v = [0; NUM_REGISTERS];
        self.i = 0;
        self.dt = 0;
        self.st = 0;
        self.pc = PROG_ADDR;
        self.sp = 0;
        self.ram = [0; MEMORY_SIZE];
        self.stack = [0; STACK_SIZE];
        self.display.cls();
        self.keys = [false; NUM_KEYS];
        if self.beeper.is_on() {
            self.beeper.turn_off();
        }

        self.ram[..FONTSET_SIZE].copy_from_slice(&FONTSET);
    }

    pub fn push(&mut self, val: u16) {
        // TODO: Check push on full stack
        self.stack[self.sp as usize] = val;
        self.sp += 1;
    }

    pub fn pop(&mut self) -> u16 {
        // TODO: Check pop on empty stack
        self.sp -= 1;
        self.stack[self.sp as usize]
    }

    /// The opcode the next `tick` will execute, without executing it.
    pub fn peek_opcode(&self) -> u16 {
        let at = |offset: usize| self.ram.get(self.pc as usize + offset).copied().unwrap_or(0);
        (u16::from(at(0)) << 8) | u16::from(at(1))
    }

    pub fn tick(&mut self) {
        let opcode = self.fetch_opcode();
        let executor = self.decode_opcode(opcode);
        executor(self, opcode);
    }

    pub fn get_display(&self) -> Display {
        self.display
    }

    pub fn keypress(&mut self, idx: usize, pressed: bool) {
        self.keys[idx] = pressed;
    }

    pub fn load(&mut self, data: &[u8]) {
        let start = PROG_ADDR as usize;
        let end = (PROG_ADDR as usize) + data.len();
        self.ram[start..end].copy_from_slice(data);
    }

    pub fn tick_timers(&mut self) {
        timer::dec_dt(self);
        sound::dec_st(self);
    }

    fn fetch_opcode(&mut self) -> u16 {
        let higher_byte = self.ram[self.pc as usize] as u16;
        let lower_byte = self.ram[(self.pc + 1) as usize] as u16;
        let opcode = (higher_byte << 8) | lower_byte;
        self.pc += 2;
        return opcode;
    }    

    fn decode_opcode(&mut self, opcode: u16) -> fn(&mut Chip8, u16) {
        let nibble1 = (opcode & 0xF000) >> 12;
        let nibble2 = (opcode & 0x0F00) >> 8;
        let nibble3 = (opcode & 0x00F0) >> 4;
        let nibble4 = opcode & 0x000F;

        match (nibble1, nibble2, nibble3, nibble4) {
            // Opcode            =>    Instruction
            (0x0, 0x0, 0x0, 0x0) => /* NOP                */ return flow::nop,
            (0x0, 0x0, 0xE, 0x0) => /* CLS                */ return display_ops::cls,
            (0x0, 0x0, 0xE, 0xE) => /* RET                */ return flow::ret,
            (0x0,   _,   _,   _) => /* SYS addr           */ return flow::nop,  // Not supported
            (0x1,   _,   _,   _) => /* JP addr            */ return flow::jp_addr,
            (0x2,   _,   _,   _) => /* CALL addr          */ return flow::call_addr,
            (0x3,   _,   _,   _) => /* SE Vx, byte        */ return condition::se_vx_byte,
            (0x4,   _,   _,   _) => /* SNE Vx, byte       */ return condition::sne_vx_byte,
            (0x5,   _,   _,   _) => /* SE Vx, Vy          */ return condition::se_vx_vy,
            (0x6,   _,   _,   _) => /* LD Vx, byte        */ return load::ld_vx_byte,
            (0x7,   _,   _,   _) => /* ADD Vx, byte       */ return math::add_vx_byte,
            (0x8,   _,   _, 0x0) => /* LD Vx, Vy          */ return load::ld_vx_vy,
            (0x8,   _,   _, 0x1) => /* OR Vx, Vy          */ return bit_operation::or_vx_vy,
            (0x8,   _,   _, 0x2) => /* AND Vx, Vy         */ return bit_operation::and_vx_vy,
            (0x8,   _,   _, 0x3) => /* XOR Vx, Vy         */ return bit_operation::xor_vx_vy,
            (0x8,   _,   _, 0x4) => /* ADD Vx, Vy         */ return math::add_vx_vy,
            (0x8,   _,   _, 0x5) => /* SUB Vx, Vy         */ return math::sub_vx_vy,
            (0x8,   _,   _, 0x6) => /* SHR Vx             */ return bit_operation::shr_vx,
            (0x8,   _,   _, 0x7) => /* SUBN Vx, Vy        */ return math::subn_vx_vy,
            (0x8,   _,   _, 0xE) => /* SHL Vx             */ return bit_operation::shl_vx,
            (0x9,   _,   _,   _) => /* SNE Vx, Vy         */ return condition::sne_vx_vy,
            (0xA,   _,   _,   _) => /* LD I, addr         */ return memory::ld_i_addr,  
            (0xB,   _,   _,   _) => /* JP V0, addr        */ return flow::jp_v0_addr,
            (0xC,   _,   _,   _) => /* RND Vx, byte       */ return random::rnd_vx_byte,
            (0xD,   _,   _,   _) => /* DRW Vx, Vy, nibble */ return display_ops::drw_vx_vy_nibble,
            (0xE,   _, 0x9, 0xE) => /* SKP Vx             */ return keyboard::skp_vx,
            (0xE,   _, 0xA, 0x1) => /* SKNP Vx            */ return keyboard::sknp_vx,
            (0xF,   _, 0x0, 0x7) => /* LD Vx, DT          */ return timer::ld_vx_dt,
            (0xF,   _, 0x0, 0xA) => /* LD Vx, K           */ return keyboard::ld_vx_k,
            (0xF,   _, 0x1, 0x5) => /* LD DT, Vx          */ return timer::ld_dt_vx,
            (0xF,   _, 0x1, 0x8) => /* LD ST, Vx          */ return sound::ld_st_vx,
            (0xF,   _, 0x1, 0xE) => /* ADD I, Vx          */ return memory::add_i_vx,
            (0xF,   _, 0x2, 0x9) => /* LD F, Vx           */ return memory::ld_f_vx,
            (0xF,   _, 0x3, 0x3) => /* LD B, Vx           */ return memory::ld_b_vx,
            (0xF,   _, 0x5, 0x5) => /* LD I, Vx           */ return memory::ld_i_vx,
            (0xF,   _, 0x6, 0x5) => /* LD Vx, I           */ return memory::ld_vx_i,
            (  _,   _,   _,   _) => unimplemented!("Unimplemented opcode: {:#04x}", opcode),
        }
    }

    // ------------------------------------------------------------------------
    // Supported chip8 instructions
    // ------------------------------------------------------------------------

}

#[cfg(test)]
mod tests {
    use super::*;
    // use crate::emulator::instructions::display;
    // use crate::emulator::instructions::flow;
    // use crate::emulator::instructions::condition;
    // use crate::emulator::instructions::load;
    // use crate::emulator::instructions::math;
    // use crate::emulator::instructions::bit_operation;
    // use crate::emulator::instructions::random;
    // use crate::emulator::instructions::keyboard;
    // use crate::emulator::instructions::timer;
    // use crate::emulator::instructions::sound;
    // use crate::emulator::instructions::memory;
    
    #[test]
    fn decode_opcode_0000() {
        // given
        let mut emulator = Chip8::new();

        // when
        let executor = emulator.decode_opcode(0x0000);

        // then
        assert_eq!(executor as usize, flow::nop as usize);
    }

    #[test]
    fn decode_opcode_00e0() {
        // given
        let mut emulator = Chip8::new();

        // when
        let executor = emulator.decode_opcode(0x00E0);

        // then
        assert_eq!(executor as usize, display::cls as usize);
    }

    #[test]
    fn decode_opcode_00ee() {
        // given
        let mut emulator = Chip8::new();

        // when
        let executor = emulator.decode_opcode(0x00EE);

        // then
        assert_eq!(executor as usize, flow::ret as usize);
    }
}