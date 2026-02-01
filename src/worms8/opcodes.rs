//! WORMS-8 Opcode definitions and decoding.
//!
//! Instruction Format:
//! - Standard CHIP-8 opcodes (0x0000-0xFFFF) are preserved
//! - Extended opcodes use the 0xF0XX range with additional bytes
//!
//! Extended Instruction Encoding:
//! - F0XX YYYY: 4-byte extended instruction
//!   - XX = subopcode
//!   - YYYY = parameters

/// Decoded instruction with all extracted fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecodedInstr {
    /// Full opcode (2-4 bytes depending on instruction type)
    pub opcode: u32,
    /// Instruction length in bytes
    pub length: u8,
    /// First nibble (instruction category)
    pub op: u8,
    /// Register X (bits 8-11 of first word)
    pub x: u8,
    /// Register Y (bits 4-7 of first word)
    pub y: u8,
    /// Low nibble of first word
    pub n: u8,
    /// Low byte of first word
    pub kk: u8,
    /// Address (12-bit) from first word
    pub nnn: u16,
    /// Extended subopcode (for F0XX instructions)
    pub subop: u8,
    /// Extended parameter word (for 4-byte instructions)
    pub param: u16,
}

impl Default for DecodedInstr {
    fn default() -> Self {
        Self {
            opcode: 0,
            length: 2,
            op: 0,
            x: 0,
            y: 0,
            n: 0,
            kk: 0,
            nnn: 0,
            subop: 0,
            param: 0,
        }
    }
}

/// Decode a 2-byte CHIP-8 style opcode.
pub fn decode(opcode: u16) -> DecodedInstr {
    DecodedInstr {
        opcode: opcode as u32,
        length: 2,
        op: ((opcode >> 12) & 0xF) as u8,
        x: ((opcode >> 8) & 0xF) as u8,
        y: ((opcode >> 4) & 0xF) as u8,
        n: (opcode & 0xF) as u8,
        kk: (opcode & 0xFF) as u8,
        nnn: opcode & 0x0FFF,
        subop: 0,
        param: 0,
    }
}

/// Decode a 4-byte extended opcode (0xF0XX YYYY format).
pub fn decode_extended(word1: u16, word2: u16) -> DecodedInstr {
    DecodedInstr {
        opcode: ((word1 as u32) << 16) | (word2 as u32),
        length: 4,
        op: ((word1 >> 12) & 0xF) as u8,
        x: ((word1 >> 8) & 0xF) as u8,
        y: ((word1 >> 4) & 0xF) as u8,
        n: (word1 & 0xF) as u8,
        kk: (word1 & 0xFF) as u8,
        nnn: word1 & 0x0FFF,
        subop: ((word1 >> 4) & 0xF) as u8,
        param: word2,
    }
}

/// Extended opcode categories (high nibble of subop for F0XX).
pub mod ext {
    /// Display operations (F00X)
    pub const DISPLAY: u8 = 0x00;
    /// Terrain operations (F01X)
    pub const TERRAIN: u8 = 0x01;
    /// Physics operations (F02X)
    pub const PHYSICS: u8 = 0x02;
    /// Math operations (F03X)
    pub const MATH: u8 = 0x03;
    /// Address operations (F04X)
    pub const ADDRESS: u8 = 0x04;
    /// Extra math operations (F06X)
    pub const MATH_EXT: u8 = 0x06;
    /// Control flow extensions (F07X)
    pub const CONTROL: u8 = 0x07;
    /// Proof verification operations (F08X)
    /// Note: Using F08X instead of F05X to avoid conflict with
    /// standard CHIP-8 Fx55 (LD [I], Vx) instruction.
    pub const PROOF: u8 = 0x08;
}

/// Display operation subcodes (F00X YYYY).
pub mod display {
    /// F000 00E0: Clear 320×200 display to color 0
    pub const CLS256: u8 = 0x00;
    /// F001 NNNN: Set palette entry NN from [I] (3 bytes RGB)
    pub const SETPAL: u8 = 0x01;
    /// F002 XYNN: Set pixel at (VX, VY) to color NN
    pub const PSET: u8 = 0x02;
    /// F003 XYNN: Get pixel at (VX, VY) into VN
    pub const PGET: u8 = 0x03;
    /// F004 XYAB: Draw line from (VX, VY) to (VA, VB) with color in VC
    pub const LINE: u8 = 0x04;
    /// F005 XYNR: Draw circle at (VX, VY) with radius VN, color in VR
    pub const CIRCLE: u8 = 0x05;
    /// F006 XYNC: Flood fill from (VX, VY) with color VN
    pub const FILL: u8 = 0x06;
    /// F007 XYWH: Blit W×H sprite from [I] to (VX, VY)
    pub const BLIT: u8 = 0x07;
    /// F008 XYWH: Fill rectangle at (VX, VY) with size (VW, VH), color in next byte
    pub const RECT: u8 = 0x08;
}

/// Terrain operation subcodes (F01X YYYY).
pub mod terrain {
    /// F010 XYNR: Create explosion at (VX, VY) with radius VN, remove terrain
    pub const EXPLODE: u8 = 0x00;
    /// F011 XXNN: Apply gravity to terrain column VX, fall distance NN
    pub const COLLAPSE: u8 = 0x01;
    /// F012 XYNN: Sample terrain at (VX, VY), result in VN (0=air, 1=solid)
    pub const TSAMPLE: u8 = 0x02;
    /// F013 XYAB: Line-of-sight check from (VX, VY) to (VA, VB), result in VF
    pub const TLINE: u8 = 0x03;
}

/// Physics operation subcodes (F02X).
pub mod physics {
    /// F020 XYNN: Set velocity X0=VX (signed), X1=VY (signed)
    pub const SETVEL: u8 = 0x00;
    /// F021 XYNN: Add to velocity X0+=VX, X1+=VY
    pub const ADDVEL: u8 = 0x01;
    /// F022 XYNN: Apply velocity to X2,X3, return collision in VF
    pub const STEP: u8 = 0x02;
    /// F023 XXNN: Bounce with elasticity NN/256
    pub const BOUNCE: u8 = 0x03;
}

/// 16-bit math operation subcodes (F03X).
pub mod math {
    /// F030 NXYN: Xn = VX:VY + Xn (16-bit add)
    pub const ADD16: u8 = 0x00;
    /// F031 NXYN: Xn = Xn - VX:VY (16-bit sub)
    pub const SUB16: u8 = 0x01;
    /// F032 XXYN: ACC = VX × VY (8×8 → 16)
    pub const MUL8: u8 = 0x02;
    /// F033 XXXN: ACC = ACC / VX, VF = remainder
    pub const DIV16: u8 = 0x03;
    /// F034 XXXN: ACC = sin(VX) × 256 (lookup table)
    pub const SIN: u8 = 0x04;
    /// F035 XXXN: ACC = cos(VX) × 256 (lookup table)
    pub const COS: u8 = 0x05;
    /// F036 NXXX: Load Xn from ACC
    pub const LDXACC: u8 = 0x06;
    /// F037 NXXX: Store Xn to ACC
    pub const STXACC: u8 = 0x07;
    /// F038 NXYY: Load Xn from VX:VY
    pub const LDX16: u8 = 0x08;
    /// F039 NXYY: Store Xn to VX:VY
    pub const STX16: u8 = 0x09;
}

/// Sound operation subcodes (F04X).
pub mod sound {
    /// F040 XXNN: Play sample from [I], length NN bytes
    pub const PLAY: u8 = 0x00;
    /// F041 XYNN: Play tone with frequency VX:VY, duration in DT
    pub const TONE: u8 = 0x01;
}

/// Proof verification operation subcodes (F08X).
///
/// These opcodes enable in-VM verification of epoch proof commitments,
/// creating true recursive proof chaining where verification is part
/// of the proven execution.
///
/// Note: Using F08X instead of F05X to avoid conflict with standard
/// CHIP-8 Fx55 (LD [I], Vx) instruction.
pub mod proof {
    /// F080: Verify epoch proof commitment
    ///
    /// Reads a 32-byte commitment hash from memory at [I] and compares
    /// it against the expected previous epoch proof hash stored in the
    /// proof context.
    ///
    /// - Sets VF = 1 if commitment matches (verification passed)
    /// - Sets VF = 0 if commitment doesn't match (verification failed)
    /// - Increments I by 32
    ///
    /// This opcode should be called at the start of each non-genesis
    /// epoch to verify the previous epoch's proof commitment.
    pub const VERIFY_COMMITMENT: u8 = 0x00;

    /// F081: Load epoch context
    ///
    /// Loads the current epoch's context into registers:
    /// - V0:V1 = epoch_id (16-bit)
    /// - V2:V3 = start_turn (16-bit)
    /// - V4:V5 = end_turn (16-bit)
    /// - VF = is_genesis (1 if epoch_id == 0)
    pub const LOAD_EPOCH_CTX: u8 = 0x01;

    /// F082: Store state hash
    ///
    /// Computes a hash of current game state and stores it at [I]:
    /// - Hashes: PC, V registers, X registers, ACC, FLAGS
    /// - Writes 32 bytes to memory starting at I
    /// - Increments I by 32
    ///
    /// Used at epoch boundaries to record state for verification.
    pub const STORE_STATE_HASH: u8 = 0x02;

    /// F083: Compare state hash
    ///
    /// Computes current state hash and compares with 32 bytes at [I]:
    /// - Sets VF = 1 if hashes match
    /// - Sets VF = 0 if hashes don't match
    /// - Increments I by 32
    ///
    /// Used to verify state continuity between epochs.
    pub const COMPARE_STATE_HASH: u8 = 0x03;

    /// F084: Mark epoch boundary
    ///
    /// Signals that an epoch boundary has been reached:
    /// - Records current turn number
    /// - Triggers epoch transition logic in the prover
    /// - V0 = new epoch_id to transition to
    ///
    /// This creates a "checkpoint" in the trace for incremental proving.
    pub const EPOCH_BOUNDARY: u8 = 0x04;

    /// F085: Get proof chain length
    ///
    /// Returns the number of verified proofs in the chain:
    /// - V0:V1 = chain length (16-bit)
    /// - VF = 1 if chain is valid, 0 if broken
    pub const GET_CHAIN_LENGTH: u8 = 0x05;
}

/// Control flow extension subcodes (F07X).
///
/// Extended control flow operations for more efficient game loops.
/// Note: These were moved from F05X to make room for proof operations.
pub mod control {
    /// F070: DJNZ - Decrement and Jump if Not Zero
    ///
    /// Decrements Vx and jumps to target address if result is not zero.
    /// Encoding: F0 70 0X 00 HH LL (6 bytes)
    /// - Vx = Vx - 1
    /// - If Vx != 0, jump to HHLL
    ///
    /// Useful for implementing efficient countdown loops.
    pub const DJNZ: u8 = 0x00;

    /// F071: JPGT - Jump if Greater Than
    ///
    /// Jumps to target address if Vx > Vy.
    /// Encoding: F0 71 XY 00 HH LL (6 bytes)
    ///
    /// Useful for comparison-based branching.
    pub const JPGT: u8 = 0x01;

    /// F072: JPLT - Jump if Less Than
    ///
    /// Jumps to target address if Vx < Vy.
    /// Encoding: F0 72 XY 00 HH LL (6 bytes)
    ///
    /// Useful for comparison-based branching.
    pub const JPLT: u8 = 0x02;
}

/// Sine lookup table (256 entries, scaled to -256..+256).
/// sin(i) * 256 for i = 0..255 (representing 0..360 degrees)
pub const SIN_TABLE: [i16; 256] = {
    let mut table = [0i16; 256];
    let mut i = 0;
    while i < 256 {
        // sin(i * 2 * PI / 256) * 256
        let angle = (i as f64) * std::f64::consts::PI * 2.0 / 256.0;
        // We need to use a const-compatible sin approximation
        // Using Taylor series approximation for compile-time evaluation
        let sin_val = const_sin(angle);
        table[i] = (sin_val * 256.0) as i16;
        i += 1;
    }
    table
};

/// Cosine lookup table (256 entries, scaled to -256..+256).
pub const COS_TABLE: [i16; 256] = {
    let mut table = [0i16; 256];
    let mut i = 0;
    while i < 256 {
        // cos(i * 2 * PI / 256) * 256 = sin((i + 64) * 2 * PI / 256) * 256
        let angle = (i as f64) * std::f64::consts::PI * 2.0 / 256.0;
        let cos_val = const_cos(angle);
        table[i] = (cos_val * 256.0) as i16;
        i += 1;
    }
    table
};

/// Const-compatible sine approximation using Taylor series.
const fn const_sin(x: f64) -> f64 {
    // Normalize to -PI..PI
    let mut x = x;
    while x > std::f64::consts::PI {
        x -= 2.0 * std::f64::consts::PI;
    }
    while x < -std::f64::consts::PI {
        x += 2.0 * std::f64::consts::PI;
    }

    // Taylor series: sin(x) = x - x^3/3! + x^5/5! - x^7/7! + ...
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let x11 = x9 * x2;

    x - x3 / 6.0 + x5 / 120.0 - x7 / 5040.0 + x9 / 362880.0 - x11 / 39916800.0
}

/// Const-compatible cosine approximation using Taylor series.
const fn const_cos(x: f64) -> f64 {
    // Normalize to -PI..PI
    let mut x = x;
    while x > std::f64::consts::PI {
        x -= 2.0 * std::f64::consts::PI;
    }
    while x < -std::f64::consts::PI {
        x += 2.0 * std::f64::consts::PI;
    }

    // Taylor series: cos(x) = 1 - x^2/2! + x^4/4! - x^6/6! + ...
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    let x8 = x6 * x2;
    let x10 = x8 * x2;

    1.0 - x2 / 2.0 + x4 / 24.0 - x6 / 720.0 + x8 / 40320.0 - x10 / 3628800.0
}

#[cfg(test)]
mod tests {
    use super::*;

    // ============================================================================
    // Decoding tests
    // ============================================================================

    #[test]
    fn test_decode_standard() {
        let instr = decode(0x6A42);
        assert_eq!(instr.op, 0x6);
        assert_eq!(instr.x, 0xA);
        assert_eq!(instr.kk, 0x42);
        assert_eq!(instr.length, 2);
    }

    #[test]
    fn test_decode_jump() {
        let instr = decode(0x1234);
        assert_eq!(instr.op, 0x1);
        assert_eq!(instr.nnn, 0x234);
    }

    #[test]
    fn test_decode_draw() {
        let instr = decode(0xD125);
        assert_eq!(instr.op, 0xD);
        assert_eq!(instr.x, 0x1);
        assert_eq!(instr.y, 0x2);
        assert_eq!(instr.n, 0x5);
    }

    #[test]
    fn test_decode_extended() {
        let instr = decode_extended(0xF002, 0x1234);
        assert_eq!(instr.length, 4);
        assert_eq!(instr.op, 0xF);
        assert_eq!(instr.x, 0x0);
        assert_eq!(instr.y, 0x0);
        assert_eq!(instr.kk, 0x02);
        assert_eq!(instr.param, 0x1234);
    }

    // ============================================================================
    // Trig table tests
    // ============================================================================

    #[test]
    fn test_sin_table_key_values() {
        // sin(0) = 0
        assert_eq!(SIN_TABLE[0], 0);

        // sin(64) = sin(90°) ≈ 256
        assert!((SIN_TABLE[64] - 256).abs() <= 1);

        // sin(128) = sin(180°) ≈ 0
        assert!(SIN_TABLE[128].abs() <= 1);

        // sin(192) = sin(270°) ≈ -256
        assert!((SIN_TABLE[192] + 256).abs() <= 1);
    }

    #[test]
    fn test_cos_table_key_values() {
        // cos(0) = 1 * 256 = 256
        assert!((COS_TABLE[0] - 256).abs() <= 1);

        // cos(64) = cos(90°) ≈ 0
        assert!(COS_TABLE[64].abs() <= 1);

        // cos(128) = cos(180°) ≈ -256
        assert!((COS_TABLE[128] + 256).abs() <= 1);

        // cos(192) = cos(270°) ≈ 0
        assert!(COS_TABLE[192].abs() <= 1);
    }

    #[test]
    fn test_sin_cos_identity() {
        // sin²(x) + cos²(x) = 1 for all x
        // In our scaled version: sin²/256² + cos²/256² ≈ 1
        for i in 0..256 {
            let s = SIN_TABLE[i] as i32;
            let c = COS_TABLE[i] as i32;
            let sum = s * s + c * c;
            // Should be close to 256² = 65536
            // Allow ~2% error due to integer rounding in lookup tables
            assert!(
                (sum - 65536).abs() < 1500,
                "sin²+cos² at {} = {} (expected ~65536)",
                i,
                sum
            );
        }
    }

    // ============================================================================
    // Opcode constant tests
    // ============================================================================

    #[test]
    fn test_display_opcodes() {
        assert_eq!(display::CLS256, 0x00);
        assert_eq!(display::SETPAL, 0x01);
        assert_eq!(display::PSET, 0x02);
        assert_eq!(display::PGET, 0x03);
        assert_eq!(display::LINE, 0x04);
        assert_eq!(display::CIRCLE, 0x05);
        assert_eq!(display::FILL, 0x06);
        assert_eq!(display::BLIT, 0x07);
        assert_eq!(display::RECT, 0x08);
    }

    #[test]
    fn test_terrain_opcodes() {
        assert_eq!(terrain::EXPLODE, 0x00);
        assert_eq!(terrain::COLLAPSE, 0x01);
        assert_eq!(terrain::TSAMPLE, 0x02);
        assert_eq!(terrain::TLINE, 0x03);
    }

    #[test]
    fn test_physics_opcodes() {
        assert_eq!(physics::SETVEL, 0x00);
        assert_eq!(physics::ADDVEL, 0x01);
        assert_eq!(physics::STEP, 0x02);
        assert_eq!(physics::BOUNCE, 0x03);
    }

    #[test]
    fn test_math_opcodes() {
        assert_eq!(math::ADD16, 0x00);
        assert_eq!(math::SUB16, 0x01);
        assert_eq!(math::MUL8, 0x02);
        assert_eq!(math::DIV16, 0x03);
        assert_eq!(math::SIN, 0x04);
        assert_eq!(math::COS, 0x05);
    }
}
