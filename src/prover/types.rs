//! Common types for the CHIP-8 prover.

use serde::{Deserialize, Serialize};
use stwo::core::channel::Blake2sChannel;
use stwo::core::fields::m31::BaseField;
use stwo::core::pcs::{CommitmentSchemeVerifier, PcsConfig};
#[allow(unused_imports)]
use stwo::core::proof::StarkProof;
use stwo::core::vcs::blake2_merkle::{Blake2sMerkleChannel, Blake2sMerkleHasher};
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::CommitmentSchemeProver;
use stwo::prover::poly::circle::CircleEvaluation;
use stwo::prover::poly::BitReversedOrder;

/// Field element type (M31 - Mersenne prime 2^31 - 1)
pub use stwo::core::fields::m31::M31;
pub use stwo::core::fields::qm31::QM31;

/// Type alias for the Merkle channel used.
pub type MerkleChannel = Blake2sMerkleChannel;

/// Type alias for the Merkle hasher used.
pub type MerkleHasher = Blake2sMerkleHasher;

/// Type alias for the channel used.
pub type Channel = Blake2sChannel;

/// Type alias for a column evaluation.
pub type ColumnEval = CircleEvaluation<SimdBackend, BaseField, BitReversedOrder>;

/// Type alias for the commitment scheme prover.
pub type CsProver<'a> = CommitmentSchemeProver<'a, SimdBackend, MerkleChannel>;

/// Type alias for the commitment scheme verifier.
pub type CsVerifier = CommitmentSchemeVerifier<MerkleChannel>;

/// The log2 of the blowup factor for FRI.
pub const LOG_BLOWUP_FACTOR: u32 = 1;

/// Number of queries for FRI protocol.
pub const N_QUERIES: usize = 3;

/// Proof of work difficulty (number of leading zero bits).
/// Use lower value for fast testing, increase for production.
#[cfg(debug_assertions)]
pub const POW_BITS: u32 = 8;

#[cfg(not(debug_assertions))]
pub const POW_BITS: u32 = 16;

/// CHIP-8 memory size (4KB).
pub const CHIP8_MEM_SIZE: usize = 4096;

/// CHIP-8 display dimensions.
pub const CHIP8_DISPLAY_WIDTH: usize = 64;
pub const CHIP8_DISPLAY_HEIGHT: usize = 32;

/// Number of CHIP-8 registers (V0-VF).
pub const CHIP8_NUM_REGISTERS: usize = 16;

/// Get the default PCS configuration for proving.
pub fn default_pcs_config() -> PcsConfig {
    PcsConfig {
        pow_bits: POW_BITS,
        fri_config: stwo::core::fri::FriConfig::new(LOG_BLOWUP_FACTOR, 1, N_QUERIES),
    }
}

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

impl PublicData {
    /// Mix public data into the Fiat-Shamir channel.
    pub fn mix_into(&self, channel: &mut Channel) {
        use stwo::core::channel::Channel as ChannelTrait;
        // Mix all public data fields
        channel.mix_u64(self.initial_pc as u64);
        channel.mix_u64(self.final_pc as u64);
        channel.mix_u64(self.num_steps);
        for &r in &self.initial_registers {
            channel.mix_u64(r as u64);
        }
        for &r in &self.final_registers {
            channel.mix_u64(r as u64);
        }
        channel.mix_u64(self.initial_i as u64);
        channel.mix_u64(self.final_i as u64);
        channel.mix_u64(self.rng_seed as u64);
        // Mix ROM commitment
        for chunk in self.rom_commitment.chunks(8) {
            let mut bytes = [0u8; 8];
            bytes[..chunk.len()].copy_from_slice(chunk);
            channel.mix_u64(u64::from_le_bytes(bytes));
        }
    }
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

impl Claim {
    /// Mix claim into the Fiat-Shamir channel.
    pub fn mix_into(&self, channel: &mut Channel) {
        use stwo::core::channel::Channel as ChannelTrait;
        channel.mix_u64(self.cpu_log_size as u64);
        channel.mix_u64(self.memory_log_size as u64);
        channel.mix_u64(self.display_log_size as u64);
    }

    /// Get all log sizes as a vector.
    pub fn log_sizes(&self) -> Vec<u32> {
        vec![self.cpu_log_size, self.memory_log_size, self.display_log_size]
    }
}

/// Interaction claim for LogUp sums.
///
/// LogUp balance invariant:
/// - memory_sum: production from memory table (+1 per entry)
/// - display_sum: production from display table (+1 per entry)
/// - cpu_sum: consumption from CPU operations = -(memory_sum + display_sum)
///
/// Total: memory_sum + display_sum + cpu_sum = 0
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractionClaim {
    /// Claimed sum for memory production (+multiplicity per entry).
    pub memory_sum: (i64, i64, i64, i64),
    /// Claimed sum for display production (+multiplicity per entry).
    pub display_sum: (i64, i64, i64, i64),
    /// Claimed sum for CPU consumption (= -(memory_sum + display_sum)).
    pub cpu_sum: (i64, i64, i64, i64),
    /// Log sizes for interaction traces.
    pub log_sizes: Vec<u32>,
}

impl InteractionClaim {
    /// Create a new interaction claim from QM31 sums.
    pub fn new(memory_sum: QM31, display_sum: QM31, cpu_sum: QM31, log_sizes: Vec<u32>) -> Self {
        Self {
            memory_sum: qm31_to_tuple(memory_sum),
            display_sum: qm31_to_tuple(display_sum),
            cpu_sum: qm31_to_tuple(cpu_sum),
            log_sizes,
        }
    }

    /// Mix interaction claim into the Fiat-Shamir channel.
    pub fn mix_into(&self, channel: &mut Channel) {
        use stwo::core::channel::Channel as ChannelTrait;
        channel.mix_felts(&[self.memory_sum_qm31()]);
        channel.mix_felts(&[self.display_sum_qm31()]);
        channel.mix_felts(&[self.cpu_sum_qm31()]);
        for &ls in &self.log_sizes {
            channel.mix_u64(ls as u64);
        }
    }

    /// Get memory sum as QM31.
    pub fn memory_sum_qm31(&self) -> QM31 {
        tuple_to_qm31(self.memory_sum)
    }

    /// Get display sum as QM31.
    pub fn display_sum_qm31(&self) -> QM31 {
        tuple_to_qm31(self.display_sum)
    }

    /// Get CPU consumption sum as QM31 (negative).
    pub fn cpu_sum_qm31(&self) -> QM31 {
        tuple_to_qm31(self.cpu_sum)
    }

    /// Get total sum (should be zero for valid proof).
    /// Total = memory_production + display_production + cpu_consumption
    pub fn total_sum(&self) -> QM31 {
        self.memory_sum_qm31() + self.display_sum_qm31() + self.cpu_sum_qm31()
    }
}

impl Default for InteractionClaim {
    fn default() -> Self {
        Self {
            memory_sum: (0, 0, 0, 0),
            display_sum: (0, 0, 0, 0),
            cpu_sum: (0, 0, 0, 0),
            log_sizes: vec![],
        }
    }
}

/// Convert QM31 to serializable tuple.
fn qm31_to_tuple(q: QM31) -> (i64, i64, i64, i64) {
    let [a, b, c, d] = q.to_m31_array();
    (a.0 as i64, b.0 as i64, c.0 as i64, d.0 as i64)
}

/// Convert tuple to QM31.
fn tuple_to_qm31(t: (i64, i64, i64, i64)) -> QM31 {
    QM31::from_u32_unchecked(t.0 as u32, t.1 as u32, t.2 as u32, t.3 as u32)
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
