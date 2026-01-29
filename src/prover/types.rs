//! Common types for the CHIP-8 prover.

use serde::{Deserialize, Serialize};

/// Field element type (M31 - Mersenne prime 2^31 - 1)
pub use stwo::core::fields::m31::M31;
pub use stwo::core::fields::qm31::QM31;

/// The log2 of the blowup factor for FRI.
pub const LOG_BLOWUP_FACTOR: u32 = 1;

/// Number of queries for FRI protocol.
pub const N_QUERIES: usize = 100;

/// Proof of work difficulty (number of leading zero bits).
pub const POW_BITS: u32 = 10;

/// CHIP-8 memory size (4KB).
pub const CHIP8_MEM_SIZE: usize = 4096;

/// CHIP-8 display dimensions.
pub const CHIP8_DISPLAY_WIDTH: usize = 64;
pub const CHIP8_DISPLAY_HEIGHT: usize = 32;

/// Number of CHIP-8 registers (V0-VF).
pub const CHIP8_NUM_REGISTERS: usize = 16;

/// Address spaces for LogUp memory relations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum AddressSpace {
    /// Register file (V0-VF)
    Register = 0,
    /// Main memory (4KB)
    Memory = 1,
    /// Display framebuffer
    Display = 2,
}

impl From<AddressSpace> for M31 {
    fn from(space: AddressSpace) -> Self {
        M31::from(space as u32)
    }
}

/// Public inputs/outputs for the CHIP-8 proof.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicData {
    /// Initial program counter (always 0x200).
    pub initial_pc: u16,
    /// Final program counter after execution.
    pub final_pc: u16,
    /// Number of executed instructions.
    pub num_steps: u64,
    /// Initial register values (all zeros typically).
    pub initial_registers: [u8; 16],
    /// Final register values.
    pub final_registers: [u8; 16],
    /// Initial I register.
    pub initial_i: u16,
    /// Final I register.
    pub final_i: u16,
    /// Hash/commitment of the ROM.
    pub rom_commitment: [u8; 32],
    /// RNG seed used for execution.
    pub rng_seed: u32,
}

/// Claim about trace sizes for each component.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claim {
    /// Log2 size of CPU trace.
    pub cpu_log_size: u32,
    /// Log2 size of memory trace.
    pub memory_log_size: u32,
    /// Log2 size of display trace.
    pub display_log_size: u32,
}

/// Interaction claim for LogUp sums.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractionClaim {
    /// Claimed sum for memory interactions (serialized QM31).
    pub memory_sum: (i64, i64, i64, i64),
    /// Claimed sum for display interactions (serialized QM31).
    pub display_sum: (i64, i64, i64, i64),
}

/// The complete proof bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chip8Proof {
    /// Public data (inputs/outputs).
    pub public_data: PublicData,
    /// Component size claims.
    pub claim: Claim,
    /// Interaction claims for LogUp.
    pub interaction_claim: InteractionClaim,
    /// Serialized STARK proof.
    pub stark_proof_bytes: Vec<u8>,
    /// Proof of work nonce.
    pub pow_nonce: u64,
}

/// Error type for proving/verification.
#[derive(Debug, thiserror::Error)]
pub enum ProverError {
    #[error("Trace generation failed: {0}")]
    TraceGeneration(String),
    #[error("Proof generation failed: {0}")]
    ProofGeneration(String),
    #[error("Verification failed: {0}")]
    Verification(String),
    #[error("Serialization error: {0}")]
    Serialization(String),
    #[error("Invalid trace: {0}")]
    InvalidTrace(String),
}
