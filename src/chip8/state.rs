//! Machine state (excluding memory/display).

use super::memory::PROGRAM_START;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Chip8State {
    pub pc: u16,
    pub i: u16,
    pub v: [u8; 16],
    pub sp: u8,
    pub stack: [u16; 16],
    pub dt: u8,
    pub st: u8,
}

impl Default for Chip8State {
    fn default() -> Self {
        Self {
            pc: PROGRAM_START,
            i: 0,
            v: [0u8; 16],
            sp: 0,
            stack: [0u16; 16],
            dt: 0,
            st: 0,
        }
    }
}
