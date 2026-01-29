//! Instruction decoding utilities.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecodedInstr {
    pub opcode: u16,
    pub n1: u8,
    pub x: u8,
    pub y: u8,
    pub n: u8,
    pub kk: u8,
    pub nnn: u16,
}

pub fn decode(opcode: u16) -> DecodedInstr {
    let n1 = ((opcode >> 12) & 0xF) as u8;
    let x = ((opcode >> 8) & 0xF) as u8;
    let y = ((opcode >> 4) & 0xF) as u8;
    let n = (opcode & 0xF) as u8;
    let kk = (opcode & 0xFF) as u8;
    let nnn = opcode & 0x0FFF;
    DecodedInstr { opcode, n1, x, y, n, kk, nnn }
}
