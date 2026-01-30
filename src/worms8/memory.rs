//! WORMS-8 Memory map (128KB addressable).
//!
//! Memory Layout:
//! - 0x00000 - 0x001FF: System/Font ROM (512 bytes)
//! - 0x00200 - 0x081FF: Game ROM (32KB)
//! - 0x08200 - 0x101FF: RAM (32KB for variables, stack, terrain)
//! - 0x10000 - 0x1F9FF: VRAM (64,000 bytes = 320×200)
//! - 0x1FA00 - 0x1FCFF: Palette RAM (768 bytes = 256×3)
//! - 0x1FD00 - 0x1FDFF: I/O Registers (256 bytes)

/// Program entry point (same as CHIP-8 for compatibility).
pub const PROGRAM_START: u32 = 0x200;

/// Memory region boundaries.
pub const FONT_START: u32 = 0x00000;
pub const FONT_SIZE: u32 = 0x00200; // 512 bytes
pub const ROM_START: u32 = 0x00200;
pub const ROM_SIZE: u32 = 0x08000; // 32KB
pub const RAM_START: u32 = 0x08200;
pub const RAM_SIZE: u32 = 0x07E00; // ~31KB (adjusted to fit before VRAM)
pub const VRAM_START: u32 = 0x10000;
pub const VRAM_SIZE: u32 = 64000; // 320 × 200
pub const PALETTE_START: u32 = 0x1FA00;
pub const PALETTE_SIZE: u32 = 768; // 256 × 3
pub const IO_START: u32 = 0x1FD00;
pub const IO_SIZE: u32 = 256;

/// Total addressable memory (128KB).
pub const MEMORY_SIZE: usize = 0x20000; // 128KB

/// Standard 4×5 CHIP-8 font (80 bytes for 0-F).
const FONT_DATA: [u8; 80] = [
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

/// WORMS-8 memory subsystem.
#[derive(Clone)]
pub struct Memory {
    /// Raw memory buffer (128KB).
    data: Vec<u8>,
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

impl Memory {
    /// Create a new memory instance with font data loaded.
    pub fn new() -> Self {
        let mut mem = Self {
            data: vec![0u8; MEMORY_SIZE],
        };
        mem.load_font();
        mem
    }

    /// Load the standard CHIP-8 font.
    fn load_font(&mut self) {
        self.data[FONT_START as usize..FONT_START as usize + FONT_DATA.len()]
            .copy_from_slice(&FONT_DATA);
    }

    /// Load a ROM into memory at the program start address.
    pub fn load_rom(&mut self, rom: &[u8]) {
        let max_size = ROM_SIZE as usize;
        let copy_size = rom.len().min(max_size);
        self.data[ROM_START as usize..ROM_START as usize + copy_size]
            .copy_from_slice(&rom[..copy_size]);
    }

    /// Read a byte from memory.
    #[inline]
    pub fn read_u8(&self, addr: u32) -> u8 {
        let idx = (addr as usize) & (MEMORY_SIZE - 1);
        self.data[idx]
    }

    /// Write a byte to memory.
    #[inline]
    pub fn write_u8(&mut self, addr: u32, value: u8) {
        let idx = (addr as usize) & (MEMORY_SIZE - 1);
        self.data[idx] = value;
    }

    /// Read a 16-bit word from memory (big-endian).
    #[inline]
    pub fn read_u16(&self, addr: u32) -> u16 {
        let hi = self.read_u8(addr) as u16;
        let lo = self.read_u8(addr + 1) as u16;
        (hi << 8) | lo
    }

    /// Write a 16-bit word to memory (big-endian).
    #[inline]
    pub fn write_u16(&mut self, addr: u32, value: u16) {
        self.write_u8(addr, (value >> 8) as u8);
        self.write_u8(addr + 1, value as u8);
    }

    /// Get a slice of memory.
    #[inline]
    pub fn slice(&self, start: u32, len: usize) -> &[u8] {
        let start_idx = (start as usize) & (MEMORY_SIZE - 1);
        let end_idx = (start_idx + len).min(MEMORY_SIZE);
        &self.data[start_idx..end_idx]
    }

    /// Get a mutable slice of memory.
    #[inline]
    pub fn slice_mut(&mut self, start: u32, len: usize) -> &mut [u8] {
        let start_idx = (start as usize) & (MEMORY_SIZE - 1);
        let end_idx = (start_idx + len).min(MEMORY_SIZE);
        &mut self.data[start_idx..end_idx]
    }

    /// Get direct access to VRAM slice (320×200 bytes).
    #[inline]
    pub fn vram(&self) -> &[u8] {
        &self.data[VRAM_START as usize..(VRAM_START + VRAM_SIZE) as usize]
    }

    /// Get mutable access to VRAM slice.
    #[inline]
    pub fn vram_mut(&mut self) -> &mut [u8] {
        &mut self.data[VRAM_START as usize..(VRAM_START + VRAM_SIZE) as usize]
    }

    /// Get direct access to palette slice (768 bytes = 256 RGB entries).
    #[inline]
    pub fn palette(&self) -> &[u8] {
        &self.data[PALETTE_START as usize..(PALETTE_START + PALETTE_SIZE) as usize]
    }

    /// Get mutable access to palette slice.
    #[inline]
    pub fn palette_mut(&mut self) -> &mut [u8] {
        &mut self.data[PALETTE_START as usize..(PALETTE_START + PALETTE_SIZE) as usize]
    }

    /// Clear all memory (except font).
    pub fn clear(&mut self) {
        self.data.fill(0);
        self.load_font();
    }

    /// Clear VRAM only.
    pub fn clear_vram(&mut self) {
        self.vram_mut().fill(0);
    }

    /// Get the address of a font character sprite (0-F).
    pub fn font_addr(digit: u8) -> u32 {
        FONT_START + (digit & 0xF) as u32 * 5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_memory_size() {
        let mem = Memory::new();
        assert_eq!(mem.data.len(), MEMORY_SIZE);
    }

    #[test]
    fn test_font_loaded() {
        let mem = Memory::new();
        // Check font for '0' (first character)
        assert_eq!(mem.read_u8(FONT_START), 0xF0);
        assert_eq!(mem.read_u8(FONT_START + 1), 0x90);
    }

    #[test]
    fn test_read_write_u8() {
        let mut mem = Memory::new();
        mem.write_u8(0x1000, 0x42);
        assert_eq!(mem.read_u8(0x1000), 0x42);
    }

    #[test]
    fn test_read_write_u16() {
        let mut mem = Memory::new();
        mem.write_u16(0x1000, 0x1234);
        assert_eq!(mem.read_u16(0x1000), 0x1234);
        // Verify byte order (big-endian)
        assert_eq!(mem.read_u8(0x1000), 0x12);
        assert_eq!(mem.read_u8(0x1001), 0x34);
    }

    #[test]
    fn test_address_wrapping() {
        let mut mem = Memory::new();
        // Write at max address should wrap
        mem.write_u8(MEMORY_SIZE as u32, 0x42);
        assert_eq!(mem.read_u8(0), 0x42);
    }

    #[test]
    fn test_load_rom() {
        let mut mem = Memory::new();
        let rom = [0x12, 0x34, 0x56, 0x78];
        mem.load_rom(&rom);
        assert_eq!(mem.read_u8(ROM_START), 0x12);
        assert_eq!(mem.read_u8(ROM_START + 1), 0x34);
        assert_eq!(mem.read_u8(ROM_START + 2), 0x56);
        assert_eq!(mem.read_u8(ROM_START + 3), 0x78);
    }

    #[test]
    fn test_vram_access() {
        let mut mem = Memory::new();
        let vram = mem.vram_mut();
        vram[0] = 0xFF;
        vram[100] = 0x42;

        assert_eq!(mem.read_u8(VRAM_START), 0xFF);
        assert_eq!(mem.read_u8(VRAM_START + 100), 0x42);
    }

    #[test]
    fn test_palette_access() {
        let mut mem = Memory::new();
        let palette = mem.palette_mut();

        // Set color 0 to red
        palette[0] = 255; // R
        palette[1] = 0;   // G
        palette[2] = 0;   // B

        assert_eq!(mem.read_u8(PALETTE_START), 255);
        assert_eq!(mem.read_u8(PALETTE_START + 1), 0);
        assert_eq!(mem.read_u8(PALETTE_START + 2), 0);
    }

    #[test]
    fn test_clear_vram() {
        let mut mem = Memory::new();
        mem.vram_mut().fill(0xFF);
        mem.clear_vram();
        assert!(mem.vram().iter().all(|&b| b == 0));
    }

    #[test]
    fn test_font_addr() {
        assert_eq!(Memory::font_addr(0), FONT_START);
        assert_eq!(Memory::font_addr(1), FONT_START + 5);
        assert_eq!(Memory::font_addr(0xF), FONT_START + 75);
    }

    #[test]
    fn test_slice() {
        let mut mem = Memory::new();
        mem.write_u8(0x1000, 0x11);
        mem.write_u8(0x1001, 0x22);
        mem.write_u8(0x1002, 0x33);

        let slice = mem.slice(0x1000, 3);
        assert_eq!(slice, &[0x11, 0x22, 0x33]);
    }

    #[test]
    fn test_memory_regions_dont_overlap() {
        // Verify memory region boundaries are correct
        assert!(FONT_START + FONT_SIZE <= ROM_START);
        assert!(ROM_START + ROM_SIZE <= RAM_START);
        assert!(RAM_START + RAM_SIZE <= VRAM_START);
        assert!(VRAM_START + VRAM_SIZE <= PALETTE_START);
        assert!(PALETTE_START + PALETTE_SIZE <= IO_START);
        assert!(IO_START + IO_SIZE <= MEMORY_SIZE as u32);
    }
}
