//! CHIP-8 memory (4KiB).

pub const MEM_SIZE: usize = 4096;
pub const PROGRAM_START: u16 = 0x200;
pub const FONT_START: u16 = 0x050;

/// Standard CHIP-8 font set (16 chars × 5 bytes), typically loaded at 0x050.
pub const FONT_SET: [u8; 80] = [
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
    0xF0, 0x80, 0xF0, 0x80, 0x80, // F
];

#[derive(Clone, Debug)]
pub struct Memory {
    bytes: [u8; MEM_SIZE],
}

impl Default for Memory {
    fn default() -> Self {
        Self { bytes: [0u8; MEM_SIZE] }
    }
}

impl Memory {
    pub fn load_font_set(&mut self) {
        let start = FONT_START as usize;
        self.bytes[start..start + FONT_SET.len()].copy_from_slice(&FONT_SET);
    }

    pub fn load_rom(&mut self, rom: &[u8]) {
        let start = PROGRAM_START as usize;
        let end = start + rom.len();
        assert!(end <= MEM_SIZE, "ROM too large");
        self.bytes[start..end].copy_from_slice(rom);
    }

    #[inline]
    pub fn read_u8(&self, addr: u16) -> u8 {
        self.bytes[addr as usize]
    }

    #[inline]
    pub fn write_u8(&mut self, addr: u16, value: u8) {
        self.bytes[addr as usize] = value;
    }

    #[inline]
    pub fn read_u16_be(&self, addr: u16) -> u16 {
        let hi = self.read_u8(addr) as u16;
        let lo = self.read_u8(addr.wrapping_add(1)) as u16;
        (hi << 8) | lo
    }

    pub fn bytes(&self) -> &[u8; MEM_SIZE] {
        &self.bytes
    }
}
