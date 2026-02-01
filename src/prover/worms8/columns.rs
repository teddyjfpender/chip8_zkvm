//! Trace column definitions for WORMS-8 proving.
//!
//! The trace is organized into four main tables:
//! 1. CPU trace: One row per executed instruction (extended registers)
//! 2. Memory trace: All memory accesses sorted for LogUp (128KB address space)
//! 3. Display trace: All pixel operations (320x200, 8-bit color)
//! 4. Terrain trace: All terrain operations (explosions, collapses, samples)

use stwo::core::fields::m31::M31;

/// Column indices for the WORMS-8 CPU trace.
///
/// Extended from CHIP-8 with:
/// - 16-bit X registers (X0-X3)
/// - 16-bit ACC accumulator
/// - FLAGS register (Zero, Carry, Negative, Overflow)
/// - Extended opcode flags for WORMS-8 instructions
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

    // Standard CHIP-8 instruction flags (indices 10-43, 34 flags)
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

    // WORMS-8 extended instruction flags (indices 44-73, 30 flags)
    // Display operations (F00x)
    pub const IS_CLS256: usize = 44;     // F000 - Clear 256-color display
    pub const IS_SETPAL: usize = 45;     // F001 - Set palette entry
    pub const IS_PSET: usize = 46;       // F002 - Plot pixel
    pub const IS_PGET: usize = 47;       // F003 - Get pixel color
    pub const IS_LINE: usize = 48;       // F004 - Draw line
    pub const IS_CIRCLE: usize = 49;     // F005 - Draw circle
    pub const IS_FILL: usize = 50;       // F006 - Flood fill
    pub const IS_BLIT: usize = 51;       // F007 - Block transfer
    pub const IS_RECT: usize = 52;       // F008 - Draw rectangle
    // Terrain operations (F01x)
    pub const IS_EXPLODE: usize = 53;    // F010 - Circular explosion
    pub const IS_COLLAPSE: usize = 54;   // F011 - Gravity collapse
    pub const IS_TSAMPLE: usize = 55;    // F012 - Sample terrain material
    pub const IS_TLINE: usize = 56;      // F013 - Terrain line check
    // Physics operations (F02x)
    pub const IS_SETVEL: usize = 57;     // F020 - Set velocity
    pub const IS_ADDVEL: usize = 58;     // F021 - Add velocity
    pub const IS_STEP: usize = 59;       // F022 - Physics step
    pub const IS_BOUNCE: usize = 60;     // F023 - Bounce off terrain
    // Math operations (F03x)
    pub const IS_ADD16: usize = 61;      // F030 - 16-bit add
    pub const IS_SUB16: usize = 62;      // F031 - 16-bit subtract
    pub const IS_MUL8: usize = 63;       // F032 - 8-bit multiply
    pub const IS_DIV16: usize = 64;      // F033 - 16-bit divide
    pub const IS_SIN: usize = 65;        // F034 - Sine lookup
    pub const IS_COS: usize = 66;        // F035 - Cosine lookup
    // Extended register operations
    pub const IS_LDX: usize = 67;        // Load X register
    pub const IS_STX: usize = 68;        // Store X register
    pub const IS_LDACC: usize = 69;      // Load accumulator
    pub const IS_STACC: usize = 70;      // Store accumulator
    // Sound operations (F04x)
    pub const IS_SFXPLAY: usize = 71;    // F040 - Play sound effect
    pub const IS_SFXSTOP: usize = 72;    // F041 - Stop sound
    pub const IS_NOP_EXT: usize = 73;    // Extended NOP/unknown

    /// Total number of instruction flags (standard + extended).
    pub const NUM_INSTRUCTION_FLAGS: usize = 64; // 34 standard + 30 extended

    // Register values before execution (V0-VF) - indices 74-89
    pub const V0: usize = 74;
    pub const V1: usize = 75;
    pub const V2: usize = 76;
    pub const V3: usize = 77;
    pub const V4: usize = 78;
    pub const V5: usize = 79;
    pub const V6: usize = 80;
    pub const V7: usize = 81;
    pub const V8: usize = 82;
    pub const V9: usize = 83;
    pub const VA: usize = 84;
    pub const VB: usize = 85;
    pub const VC: usize = 86;
    pub const VD: usize = 87;
    pub const VE: usize = 88;
    pub const VF: usize = 89;

    // Extended 16-bit registers (X0-X3) - indices 90-93
    pub const X0: usize = 90;
    pub const X1: usize = 91;
    pub const X2: usize = 92;
    pub const X3: usize = 93;

    // 16-bit accumulator - index 94
    pub const ACC: usize = 94;

    // FLAGS register components - indices 95-98
    pub const FLAG_ZERO: usize = 95;
    pub const FLAG_CARRY: usize = 96;
    pub const FLAG_NEGATIVE: usize = 97;
    pub const FLAG_OVERFLOW: usize = 98;

    // Other state - indices 99-109
    pub const I_REG: usize = 99;        // 17-bit I register (128KB address space)
    pub const SP: usize = 100;
    pub const DT: usize = 101;
    pub const ST: usize = 102;
    pub const RNG_STATE: usize = 103;
    pub const RNG_OUTPUT: usize = 104;
    pub const KEY_MASK: usize = 105;
    pub const NEXT_PC: usize = 106;
    pub const ALU_CARRY: usize = 107;
    pub const MEM_OP_COUNT: usize = 108;
    pub const PIXEL_OP_COUNT: usize = 109;
    pub const TERRAIN_OP_COUNT: usize = 110;
    pub const TIMER_TICK: usize = 111;
    /// Turn number this instruction belongs to (for epoch filtering).
    pub const TURN_NUMBER: usize = 112;

    /// Total number of CPU columns.
    pub const NUM_COLUMNS: usize = 113;
}

/// Column indices for the WORMS-8 memory trace.
/// Extended to support 128KB address space (17-bit addresses).
pub mod memory {
    /// Address space (0=register, 1=memory, 2=display, 3=terrain).
    pub const ADDR_SPACE: usize = 0;
    /// 17-bit address (supports 128KB).
    pub const ADDR: usize = 1;
    /// Clock cycle.
    pub const CLK: usize = 2;
    /// Value (8-bit for memory, can be extended).
    pub const VALUE: usize = 3;
    /// Is this a write operation?
    pub const IS_WRITE: usize = 4;
    /// Multiplicity for LogUp.
    pub const MULTIPLICITY: usize = 5;
    /// Previous clock for this address.
    pub const PREV_CLK: usize = 6;
    /// Previous value at this address.
    pub const PREV_VALUE: usize = 7;
    /// Is this the first access to this address?
    pub const IS_FIRST_ACCESS: usize = 8;

    pub const NUM_COLUMNS: usize = 9;
}

/// Column indices for the WORMS-8 display trace.
/// Extended for 320x200 resolution with 8-bit color.
pub mod display {
    /// Clock cycle.
    pub const CLK: usize = 0;
    /// X coordinate (0-319).
    pub const X: usize = 1;
    /// Y coordinate (0-199).
    pub const Y: usize = 2;
    /// Previous color value (8-bit).
    pub const PREV_VALUE: usize = 3;
    /// New color value (8-bit).
    pub const NEW_VALUE: usize = 4;
    /// Operation type (0=set, 1=xor, 2=blend).
    pub const OP_TYPE: usize = 5;
    /// Multiplicity for LogUp.
    pub const MULTIPLICITY: usize = 6;

    pub const NUM_COLUMNS: usize = 7;
}

/// Column indices for the WORMS-8 terrain trace.
/// Records terrain modifications for proving.
pub mod terrain {
    /// Clock cycle.
    pub const CLK: usize = 0;
    /// Operation type (0=explode, 1=collapse, 2=sample, 3=modify).
    pub const OP_TYPE: usize = 1;
    /// Center/start X coordinate.
    pub const X: usize = 2;
    /// Center/start Y coordinate.
    pub const Y: usize = 3;
    /// Radius (for explosions) or end X (for line ops).
    pub const PARAM1: usize = 4;
    /// Power (for explosions) or end Y (for line ops).
    pub const PARAM2: usize = 5;
    /// Pixels affected/destroyed.
    pub const PIXELS_AFFECTED: usize = 6;
    /// Material sampled (for TSAMPLE).
    pub const MATERIAL: usize = 7;
    /// Multiplicity for LogUp.
    pub const MULTIPLICITY: usize = 8;

    pub const NUM_COLUMNS: usize = 9;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cpu_column_count() {
        // Verify column count matches expected layout
        assert_eq!(cpu::NUM_COLUMNS, 113);
        // Verify TURN_NUMBER is the last column before NUM_COLUMNS
        assert_eq!(cpu::TURN_NUMBER, 112);
    }

    #[test]
    fn test_memory_column_count() {
        assert_eq!(memory::NUM_COLUMNS, 9);
    }

    #[test]
    fn test_display_column_count() {
        assert_eq!(display::NUM_COLUMNS, 7);
    }

    #[test]
    fn test_terrain_column_count() {
        assert_eq!(terrain::NUM_COLUMNS, 9);
    }

    #[test]
    fn test_field_conversions() {
        assert_eq!(u8_to_m31(255), M31::from(255u32));
        assert_eq!(u16_to_m31(65535), M31::from(65535u32));
        assert_eq!(bool_to_m31(true), M31::from(1u32));
        assert_eq!(bool_to_m31(false), M31::from(0u32));
    }
}
