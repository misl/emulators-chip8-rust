//! Turns CHIP-8 opcodes into assembly-style text, using the mnemonics from
//! Cowgod's CHIP-8 reference (the same names as the table in `mod.rs`).

/// One disassembled instruction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub addr: u16,
    pub opcode: u16,
    pub text: String,
}

/// The text for one opcode, e.g. `0x6A02` -> `LD VA, 0x02`. Words that are
/// not an instruction (sprite data, for example) come out as `DW 0x....`.
pub fn disassemble(opcode: u16) -> String {
    let x = (opcode & 0x0F00) >> 8;
    let y = (opcode & 0x00F0) >> 4;
    let n = opcode & 0x000F;
    let kk = opcode & 0x00FF;
    let nnn = opcode & 0x0FFF;

    match (opcode >> 12, x, y, n) {
        (0x0, 0x0, 0x0, 0x0) => "NOP".into(),
        (0x0, 0x0, 0xE, 0x0) => "CLS".into(),
        (0x0, 0x0, 0xE, 0xE) => "RET".into(),
        (0x0, _, _, _) => format!("SYS {nnn:#05X}"),
        (0x1, _, _, _) => format!("JP {nnn:#05X}"),
        (0x2, _, _, _) => format!("CALL {nnn:#05X}"),
        (0x3, _, _, _) => format!("SE V{x:X}, {kk:#04X}"),
        (0x4, _, _, _) => format!("SNE V{x:X}, {kk:#04X}"),
        (0x5, _, _, 0x0) => format!("SE V{x:X}, V{y:X}"),
        (0x6, _, _, _) => format!("LD V{x:X}, {kk:#04X}"),
        (0x7, _, _, _) => format!("ADD V{x:X}, {kk:#04X}"),
        (0x8, _, _, 0x0) => format!("LD V{x:X}, V{y:X}"),
        (0x8, _, _, 0x1) => format!("OR V{x:X}, V{y:X}"),
        (0x8, _, _, 0x2) => format!("AND V{x:X}, V{y:X}"),
        (0x8, _, _, 0x3) => format!("XOR V{x:X}, V{y:X}"),
        (0x8, _, _, 0x4) => format!("ADD V{x:X}, V{y:X}"),
        (0x8, _, _, 0x5) => format!("SUB V{x:X}, V{y:X}"),
        (0x8, _, _, 0x6) => format!("SHR V{x:X}"),
        (0x8, _, _, 0x7) => format!("SUBN V{x:X}, V{y:X}"),
        (0x8, _, _, 0xE) => format!("SHL V{x:X}"),
        (0x9, _, _, 0x0) => format!("SNE V{x:X}, V{y:X}"),
        (0xA, _, _, _) => format!("LD I, {nnn:#05X}"),
        (0xB, _, _, _) => format!("JP V0, {nnn:#05X}"),
        (0xC, _, _, _) => format!("RND V{x:X}, {kk:#04X}"),
        (0xD, _, _, _) => format!("DRW V{x:X}, V{y:X}, {n:#X}"),
        (0xE, _, 0x9, 0xE) => format!("SKP V{x:X}"),
        (0xE, _, 0xA, 0x1) => format!("SKNP V{x:X}"),
        (0xF, _, 0x0, 0x7) => format!("LD V{x:X}, DT"),
        (0xF, _, 0x0, 0xA) => format!("LD V{x:X}, K"),
        (0xF, _, 0x1, 0x5) => format!("LD DT, V{x:X}"),
        (0xF, _, 0x1, 0x8) => format!("LD ST, V{x:X}"),
        (0xF, _, 0x1, 0xE) => format!("ADD I, V{x:X}"),
        (0xF, _, 0x2, 0x9) => format!("LD F, V{x:X}"),
        (0xF, _, 0x3, 0x3) => format!("LD B, V{x:X}"),
        (0xF, _, 0x5, 0x5) => format!("LD [I], V{x:X}"),
        (0xF, _, 0x6, 0x5) => format!("LD V{x:X}, [I]"),
        _ => format!("DW {opcode:#06X}"),
    }
}

/// Disassembles a ROM two bytes at a time, as loaded at `base`. A ROM mixes
/// code and data, so data words show up as `DW` lines. An odd trailing byte
/// is padded with zero.
pub fn listing(rom: &[u8], base: u16) -> Vec<Line> {
    rom.chunks(2)
        .enumerate()
        .map(|(i, pair)| {
            let opcode = (u16::from(pair[0]) << 8) | u16::from(*pair.get(1).unwrap_or(&0));
            Line {
                addr: base + (i as u16) * 2,
                opcode,
                text: disassemble(opcode),
            }
        })
        .collect()
}
