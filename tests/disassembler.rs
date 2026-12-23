use chip8::emulator::disassembler::{disassemble, listing};

#[test]
fn names_the_common_instructions() {
    for (opcode, text) in [
        (0x00E0, "CLS"),
        (0x00EE, "RET"),
        (0x1228, "JP 0x228"),
        (0x2300, "CALL 0x300"),
        (0x3A10, "SE VA, 0x10"),
        (0x6A02, "LD VA, 0x02"),
        (0x7101, "ADD V1, 0x01"),
        (0x8124, "ADD V1, V2"),
        (0x8126, "SHR V1"),
        (0xA2EA, "LD I, 0x2EA"),
        (0xC4FF, "RND V4, 0xFF"),
        (0xD01F, "DRW V0, V1, 0xF"),
        (0xE09E, "SKP V0"),
        (0xE5A1, "SKNP V5"),
        (0xF518, "LD ST, V5"),
        (0xF065, "LD V0, [I]"),
        (0x5121, "DW 0x5121"),
    ] {
        assert_eq!(disassemble(opcode), text, "{opcode:#06X}");
    }
}

#[test]
fn lists_a_rom_from_its_load_address() {
    let lines = listing(&[0x00, 0xE0, 0xA2, 0xEA, 0xFF], 0x200);
    assert_eq!(lines.len(), 3);
    assert_eq!((lines[1].addr, lines[1].opcode), (0x202, 0xA2EA));
    assert_eq!(lines[1].text, "LD I, 0x2EA");
    assert_eq!(lines[2].opcode, 0xFF00);
}
