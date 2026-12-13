use crate::emulator::Chip8;

// NOP
pub fn nop(_emulator: &mut Chip8, _opcode: u16) {
    // no operation
}

// 00EE - RET
// Return from a subroutine.
//
// The interpreter sets the program counter to the address at the top of the stack, then subtracts 1 from the stack pointer.
pub fn ret(emulator: &mut Chip8, _opcode: u16) {
    let ret_addr = emulator.pop();
    emulator.pc = ret_addr;
}

// 1nnn - JP addr
// Jump to location nnn.
//
// The interpreter sets the program counter to nnn.
pub fn jp_addr(emulator: &mut Chip8, opcode: u16) {
    let nnn = opcode & 0xFFF;
    emulator.pc = nnn;
}

// Bnnn - JP V0, addr
// Jump to location nnn + V0.
//
// The program counter is set to nnn plus the value of V0.
pub fn jp_v0_addr(emulator: &mut Chip8, opcode: u16) {
    let nnn = opcode & 0xFFF;
    emulator.pc = (emulator.v[0] as u16) + nnn;
}

// 2nnn - CALL addr
// Call subroutine at nnn.
//
// The interpreter increments the stack pointer, then puts the current PC on the top of the stack. The PC is then set to nnn.
pub fn call_addr(emulator: &mut Chip8, opcode: u16) {
    let nnn = opcode & 0xFFF;
    emulator.push(emulator.pc);
    emulator.pc = nnn;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nop() {
       // given
        let mut emulator = Chip8::new();

        // when
        super::nop(&mut emulator, 0x0000 as u16);  // NOP  -->  nothing happens

        // then
        for i in 0..emulator.v.len() {
            assert_eq!(emulator.v[i], 0)
        }
        assert_eq!(emulator.i, 0);
        assert_eq!(emulator.dt, 0);
        assert_eq!(emulator.st, 0);
        assert_eq!(emulator.pc, 0x0200);
        assert_eq!(emulator.sp, 0);
        for i in 0x0200..emulator.ram.len() {
            assert_eq!(emulator.ram[i], 0)
        }
        for i in 0..emulator.stack.len() {
            assert_eq!(emulator.stack[i], 0)
        }
        for i in 0..emulator.keys.len() {
            assert_eq!(emulator.keys[i], false)
        }
    }

    #[test]
    fn ret() {
       // given
        let mut emulator = Chip8::new();
        emulator.push(0x0200);
        emulator.push(0x0400);

        // when
        super::ret(&mut emulator, 0x00EE as u16);  // RET  -->  PC = top stack

        // then
        assert_eq!(emulator.pc, 0x0400);
        assert_eq!(emulator.sp, 1)
    }

    #[test]
    fn jp_addr() {
       // given
        let mut emulator = Chip8::new();

        // when
        super::jp_addr(&mut emulator, 0x1325 as u16);  // JP 0x325  -->  PC = 0x325

        // then
        assert_eq!(emulator.pc, 0x0325);
    }

    #[test]
    fn jp_v0_addr() {
       // given
        let mut emulator = Chip8::new();
        emulator.v[0] = 0x10;

        // when
        super::jp_v0_addr(&mut emulator, 0xB325 as u16);  // JP V0, 0x325  -->  PC = 0x325

        // then
        assert_eq!(emulator.pc, 0x0335);
    }

    #[test]
    fn call() {
       // given
        let mut emulator = Chip8::new();
        emulator.pc = 0x1234;

        // when
        super::call_addr(&mut emulator, 0x2325 as u16);  // CALL 0x325  -->  PC = 0x325

        // then
        assert_eq!(emulator.pc, 0x0325);
        assert_eq!(emulator.sp, 1);
        assert_eq!(emulator.stack[0], 0x1234);
    }
}