//! Trace column definitions for CHIP-8 proving.
//!
//! The trace is organized into three main tables:
//! 1. CPU trace: One row per executed instruction
//! 2. Memory trace: All memory accesses sorted for LogUp
//! 3. Display trace: All pixel operations

use stwo::core::fields::m31::M31;

/// Column indices for the CPU trace.
///
/// Each row represents one executed instruction.
pub mod cpu {
    /// Clock cycle (instruction number).
    pub const CLK: usize = 0;
    /// Program counter before execution.
    pub const PC: usize = 1;
    /// Opcode high byte.
    pub const OPCODE_HI: usize = 2;
    /// Opcode low byte.
    pub const OPCODE_LO: usize = 3;

    // Decoded instruction fields
    /// First nibble (instruction type).
    pub const N1: usize = 4;
    /// Register index X.
    pub const X: usize = 5;
    /// Register index Y.
    pub const Y: usize = 6;
    /// Fourth nibble.
    pub const N: usize = 7;
    /// Immediate byte (kk).
    pub const KK: usize = 8;
    /// 12-bit address (nnn).
    pub const NNN: usize = 9;

    // Instruction type flags (one-hot encoded) - starting at 10
    pub const IS_CLS: usize = 10;
    pub const IS_RET: usize = 11;
    pub const IS_JP: usize = 12;
    pub const IS_CALL: usize = 13;
    pub const IS_SE_VX_BYTE: usize = 14;
    pub const IS_SNE_VX_BYTE: usize = 15;
    pub const IS_SE_VX_VY: usize = 16;
    pub const IS_LD_VX_BYTE: usize = 17;
    pub const IS_ADD_VX_BYTE: usize = 18;
    pub const IS_LD_VX_VY: usize = 19;
    pub const IS_OR: usize = 20;
    pub const IS_AND: usize = 21;
    pub const IS_XOR: usize = 22;
    pub const IS_ADD_VX_VY: usize = 23;
    pub const IS_SUB: usize = 24;
    pub const IS_SHR: usize = 25;
    pub const IS_SUBN: usize = 26;
    pub const IS_SHL: usize = 27;
    pub const IS_SNE_VX_VY: usize = 28;
    pub const IS_LD_I: usize = 29;
    pub const IS_JP_V0: usize = 30;
    pub const IS_RND: usize = 31;
    pub const IS_DRW: usize = 32;
    pub const IS_SKP: usize = 33;
    pub const IS_SKNP: usize = 34;
    pub const IS_LD_VX_DT: usize = 35;
    pub const IS_LD_VX_K: usize = 36;
    pub const IS_LD_DT_VX: usize = 37;
    pub const IS_LD_ST_VX: usize = 38;
    pub const IS_ADD_I_VX: usize = 39;
    pub const IS_LD_F_VX: usize = 40;
    pub const IS_LD_B_VX: usize = 41;
    pub const IS_LD_I_VX: usize = 42;
    pub const IS_LD_VX_I: usize = 43;

    // Register values before execution (V0-VF)
    pub const V0: usize = 44;
    pub const V1: usize = 45;
    pub const V2: usize = 46;
    pub const V3: usize = 47;
    pub const V4: usize = 48;
    pub const V5: usize = 49;
    pub const V6: usize = 50;
    pub const V7: usize = 51;
    pub const V8: usize = 52;
    pub const V9: usize = 53;
    pub const VA: usize = 54;
    pub const VB: usize = 55;
    pub const VC: usize = 56;
    pub const VD: usize = 57;
    pub const VE: usize = 58;
    pub const VF: usize = 59;

    // Other state
    pub const I_REG: usize = 60;
    pub const SP: usize = 61;
    pub const DT: usize = 62;
    pub const ST: usize = 63;
    pub const RNG_STATE: usize = 64;
    pub const RNG_OUTPUT: usize = 65;
    pub const KEY_MASK: usize = 66;
    pub const NEXT_PC: usize = 67;
    pub const ALU_CARRY: usize = 68;
    pub const MEM_OP_COUNT: usize = 69;
    pub const PIXEL_OP_COUNT: usize = 70;
    pub const TIMER_TICK: usize = 71;

    /// Total number of CPU columns.
    pub const NUM_COLUMNS: usize = 72;
}

/// Column indices for the memory trace.
/// In unified tree layout, memory columns start at offset MEMORY_OFFSET (after CPU columns).
pub mod memory {
    /// Offset for memory columns in unified trace (after 72 CPU columns).
    pub const MEMORY_OFFSET: usize = super::cpu::NUM_COLUMNS;

    pub const ADDR_SPACE: usize = 0;
    pub const ADDR: usize = 1;
    pub const CLK: usize = 2;
    pub const VALUE: usize = 3;
    pub const IS_WRITE: usize = 4;
    pub const MULTIPLICITY: usize = 5;
    pub const PREV_CLK: usize = 6;
    pub const PREV_VALUE: usize = 7;
    /// 1 if this is the first access to this address, 0 otherwise.
    /// Used to gate read consistency constraints (first reads establish initial value).
    pub const IS_FIRST_ACCESS: usize = 8;

    pub const NUM_COLUMNS: usize = 9;
}

/// Column indices for the display trace.
pub mod display {
    pub const CLK: usize = 0;
    pub const X: usize = 1;
    pub const Y: usize = 2;
    pub const PREV_VALUE: usize = 3;
    pub const NEW_VALUE: usize = 4;
    pub const COLLISION: usize = 5;
    pub const MULTIPLICITY: usize = 6;

    pub const NUM_COLUMNS: usize = 7;
}

/// Helper to convert u8 to field element.
#[inline]
pub fn u8_to_m31(v: u8) -> M31 {
    M31::from(v as u32)
}

/// Helper to convert u16 to field element.
#[inline]
pub fn u16_to_m31(v: u16) -> M31 {
    M31::from(v as u32)
}

/// Helper to convert u32 to field element.
#[inline]
pub fn u32_to_m31(v: u32) -> M31 {
    M31::from(v)
}

/// Helper to convert bool to field element.
#[inline]
pub fn bool_to_m31(v: bool) -> M31 {
    M31::from(v as u32)
}
