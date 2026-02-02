//! WORMS-8 CPU state (registers, flags, stack).
//!
//! Extended from CHIP-8 with:
//! - X0-X3: 4 × 16-bit extended registers (for coordinates, physics)
//! - ACC: 16-bit accumulator (for 16-bit math results)
//! - FLAGS: 8-bit flags register (Zero, Carry, Negative, Overflow)

#[cfg(feature = "stwo")]
use serde::{Deserialize, Serialize};

use super::memory::PROGRAM_START;

/// CPU flags register bits.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "stwo", derive(Serialize, Deserialize))]
pub struct Flags {
    /// Zero flag - set when result is zero
    pub zero: bool,
    /// Carry flag - set on unsigned overflow/underflow
    pub carry: bool,
    /// Negative flag - set when result is negative (MSB set)
    pub negative: bool,
    /// Overflow flag - set on signed overflow
    pub overflow: bool,
}

impl Flags {
    /// Convert flags to 8-bit representation.
    pub fn to_u8(self) -> u8 {
        let mut v = 0u8;
        if self.zero { v |= 0x01; }
        if self.carry { v |= 0x02; }
        if self.negative { v |= 0x04; }
        if self.overflow { v |= 0x08; }
        v
    }

    /// Create flags from 8-bit representation.
    pub fn from_u8(v: u8) -> Self {
        Self {
            zero: (v & 0x01) != 0,
            carry: (v & 0x02) != 0,
            negative: (v & 0x04) != 0,
            overflow: (v & 0x08) != 0,
        }
    }

    /// Update flags based on 8-bit result.
    pub fn update_8bit(&mut self, result: u8, carry: bool, overflow: bool) {
        self.zero = result == 0;
        self.carry = carry;
        self.negative = (result & 0x80) != 0;
        self.overflow = overflow;
    }

    /// Update flags based on 16-bit result.
    pub fn update_16bit(&mut self, result: u16, carry: bool, overflow: bool) {
        self.zero = result == 0;
        self.carry = carry;
        self.negative = (result & 0x8000) != 0;
        self.overflow = overflow;
    }
}

/// WORMS-8 CPU state.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "stwo", derive(Serialize, Deserialize))]
pub struct Worms8State {
    /// Program counter (17-bit addressable, but stored in 32-bit for simplicity)
    pub pc: u32,
    /// Index register (17-bit addressable)
    pub i: u32,
    /// General purpose registers V0-VF (CHIP-8 compatible)
    pub v: [u8; 16],
    /// Stack pointer
    pub sp: u8,
    /// Call stack (CHIP-8 compatible)
    pub stack: [u32; 16],
    /// Delay timer
    pub dt: u8,
    /// Sound timer
    pub st: u8,
    /// Extended 16-bit registers X0-X3 (coordinates, physics)
    pub x: [u16; 4],
    /// 16-bit accumulator (for math results)
    pub acc: u16,
    /// CPU flags
    pub flags: Flags,
}

impl Default for Worms8State {
    fn default() -> Self {
        Self {
            pc: PROGRAM_START,
            i: 0,
            v: [0u8; 16],
            sp: 0,
            stack: [0u32; 16],
            dt: 0,
            st: 0,
            x: [0u16; 4],
            acc: 0,
            flags: Flags::default(),
        }
    }
}

impl Worms8State {
    /// Reset state to initial values.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Get the value of register Vx.
    #[inline]
    pub fn get_v(&self, x: u8) -> u8 {
        self.v[(x & 0xF) as usize]
    }

    /// Set the value of register Vx.
    #[inline]
    pub fn set_v(&mut self, x: u8, value: u8) {
        self.v[(x & 0xF) as usize] = value;
    }

    /// Get the value of extended register Xn.
    #[inline]
    pub fn get_x(&self, n: u8) -> u16 {
        self.x[(n & 0x3) as usize]
    }

    /// Set the value of extended register Xn.
    #[inline]
    pub fn set_x(&mut self, n: u8, value: u16) {
        self.x[(n & 0x3) as usize] = value;
    }

    /// Combine two V registers into a 16-bit value (Vx as high byte, Vy as low byte).
    #[inline]
    pub fn combine_v(&self, x: u8, y: u8) -> u16 {
        ((self.get_v(x) as u16) << 8) | (self.get_v(y) as u16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flags_roundtrip() {
        let flags = Flags {
            zero: true,
            carry: false,
            negative: true,
            overflow: false,
        };
        let byte = flags.to_u8();
        let restored = Flags::from_u8(byte);
        assert_eq!(flags, restored);
    }

    #[test]
    fn test_flags_all_set() {
        let flags = Flags {
            zero: true,
            carry: true,
            negative: true,
            overflow: true,
        };
        assert_eq!(flags.to_u8(), 0x0F);
    }

    #[test]
    fn test_flags_update_8bit() {
        let mut flags = Flags::default();

        // Zero result
        flags.update_8bit(0, false, false);
        assert!(flags.zero);
        assert!(!flags.negative);

        // Negative result (MSB set)
        flags.update_8bit(0x80, false, false);
        assert!(!flags.zero);
        assert!(flags.negative);

        // With carry
        flags.update_8bit(0x10, true, false);
        assert!(flags.carry);
    }

    #[test]
    fn test_flags_update_16bit() {
        let mut flags = Flags::default();

        // Zero result
        flags.update_16bit(0, false, false);
        assert!(flags.zero);
        assert!(!flags.negative);

        // Negative result (MSB set)
        flags.update_16bit(0x8000, false, false);
        assert!(!flags.zero);
        assert!(flags.negative);
    }

    #[test]
    fn test_state_default() {
        let state = Worms8State::default();
        assert_eq!(state.pc, PROGRAM_START);
        assert_eq!(state.i, 0);
        assert_eq!(state.v, [0u8; 16]);
        assert_eq!(state.sp, 0);
        assert_eq!(state.x, [0u16; 4]);
        assert_eq!(state.acc, 0);
    }

    #[test]
    fn test_get_set_v() {
        let mut state = Worms8State::default();
        state.set_v(5, 0x42);
        assert_eq!(state.get_v(5), 0x42);

        // Test wrapping (index & 0xF)
        state.set_v(0x15, 0x99);
        assert_eq!(state.get_v(5), 0x99);
    }

    #[test]
    fn test_get_set_x() {
        let mut state = Worms8State::default();
        state.set_x(2, 0x1234);
        assert_eq!(state.get_x(2), 0x1234);

        // Test wrapping (index & 0x3)
        state.set_x(6, 0xABCD); // 6 & 3 = 2
        assert_eq!(state.get_x(2), 0xABCD);
    }

    #[test]
    fn test_combine_v() {
        let mut state = Worms8State::default();
        state.set_v(0, 0x12);
        state.set_v(1, 0x34);
        assert_eq!(state.combine_v(0, 1), 0x1234);
    }

    #[test]
    fn test_reset() {
        let mut state = Worms8State::default();
        state.pc = 0x5000;
        state.v[0] = 0xFF;
        state.acc = 0x1234;

        state.reset();

        assert_eq!(state.pc, PROGRAM_START);
        assert_eq!(state.v[0], 0);
        assert_eq!(state.acc, 0);
    }
}
