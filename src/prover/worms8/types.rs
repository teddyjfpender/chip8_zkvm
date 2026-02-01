//! Common types for the WORMS-8 prover.

use serde::{Deserialize, Serialize};
use stwo::core::channel::Blake2sChannel;
use stwo::core::fields::m31::BaseField;
use stwo::core::pcs::{CommitmentSchemeVerifier, PcsConfig};
use stwo::core::vcs::blake2_merkle::{Blake2sMerkleChannel, Blake2sMerkleHasher};
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::poly::circle::CircleEvaluation;
use stwo::prover::poly::BitReversedOrder;
use stwo::prover::CommitmentSchemeProver;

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
#[cfg(debug_assertions)]
pub const POW_BITS: u32 = 8;

#[cfg(not(debug_assertions))]
pub const POW_BITS: u32 = 16;

/// WORMS-8 memory size (128KB).
pub const WORMS8_MEM_SIZE: usize = 128 * 1024;

/// WORMS-8 display dimensions.
pub const WORMS8_DISPLAY_WIDTH: usize = 320;
pub const WORMS8_DISPLAY_HEIGHT: usize = 200;

/// Number of standard registers (V0-VF).
pub const WORMS8_NUM_V_REGISTERS: usize = 16;

/// Number of extended 16-bit registers (X0-X3).
pub const WORMS8_NUM_X_REGISTERS: usize = 4;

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
    /// Register file (V0-VF, X0-X3, ACC, FLAGS)
    Register = 0,
    /// Main memory (128KB)
    Memory = 1,
    /// Display framebuffer (320x200x8bit = 64KB)
    Display = 2,
    /// Terrain data
    Terrain = 3,
}

impl From<AddressSpace> for M31 {
    fn from(space: AddressSpace) -> Self {
        M31::from(space as u32)
    }
}

/// Terrain operation types for LogUp relations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TerrainOpType {
    /// Circular explosion.
    Explode = 0,
    /// Gravity collapse.
    Collapse = 1,
    /// Sample material at point.
    Sample = 2,
    /// Direct modification.
    Modify = 3,
    /// Line check.
    LineCheck = 4,
}

impl From<TerrainOpType> for M31 {
    fn from(op: TerrainOpType) -> Self {
        M31::from(op as u32)
    }
}

/// Display operation types for extended display trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum DisplayOpType {
    /// Set pixel to color.
    Set = 0,
    /// XOR pixel with color.
    Xor = 1,
    /// Blend pixel with color.
    Blend = 2,
}

impl From<DisplayOpType> for M31 {
    fn from(op: DisplayOpType) -> Self {
        M31::from(op as u32)
    }
}

/// Public inputs/outputs for the WORMS-8 proof.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Worms8PublicData {
    /// Initial program counter (always 0x200).
    pub initial_pc: u32,
    /// Final program counter after execution.
    pub final_pc: u32,
    /// Number of executed instructions.
    pub num_steps: u64,
    /// Initial V register values (all zeros typically).
    pub initial_v_registers: [u8; 16],
    /// Final V register values.
    pub final_v_registers: [u8; 16],
    /// Initial X register values (16-bit).
    pub initial_x_registers: [u16; 4],
    /// Final X register values.
    pub final_x_registers: [u16; 4],
    /// Initial accumulator.
    pub initial_acc: u16,
    /// Final accumulator.
    pub final_acc: u16,
    /// Initial I register.
    pub initial_i: u32,
    /// Final I register.
    pub final_i: u32,
    /// Hash/commitment of the ROM.
    pub rom_commitment: [u8; 32],
    /// RNG seed used for execution.
    pub rng_seed: u32,
    /// Terrain generation seed.
    pub terrain_seed: u32,
}

impl Worms8PublicData {
    /// Mix public data into the Fiat-Shamir channel.
    pub fn mix_into(&self, channel: &mut Channel) {
        use stwo::core::channel::Channel as ChannelTrait;

        channel.mix_u64(self.initial_pc as u64);
        channel.mix_u64(self.final_pc as u64);
        channel.mix_u64(self.num_steps);

        for &r in &self.initial_v_registers {
            channel.mix_u64(r as u64);
        }
        for &r in &self.final_v_registers {
            channel.mix_u64(r as u64);
        }
        for &r in &self.initial_x_registers {
            channel.mix_u64(r as u64);
        }
        for &r in &self.final_x_registers {
            channel.mix_u64(r as u64);
        }

        channel.mix_u64(self.initial_acc as u64);
        channel.mix_u64(self.final_acc as u64);
        channel.mix_u64(self.initial_i as u64);
        channel.mix_u64(self.final_i as u64);
        channel.mix_u64(self.rng_seed as u64);
        channel.mix_u64(self.terrain_seed as u64);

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
pub struct Worms8Claim {
    /// Log2 size of CPU trace.
    pub cpu_log_size: u32,
    /// Log2 size of memory trace.
    pub memory_log_size: u32,
    /// Log2 size of display trace.
    pub display_log_size: u32,
    /// Log2 size of terrain trace.
    pub terrain_log_size: u32,
}

impl Worms8Claim {
    /// Mix claim into the Fiat-Shamir channel.
    pub fn mix_into(&self, channel: &mut Channel) {
        use stwo::core::channel::Channel as ChannelTrait;
        channel.mix_u64(self.cpu_log_size as u64);
        channel.mix_u64(self.memory_log_size as u64);
        channel.mix_u64(self.display_log_size as u64);
        channel.mix_u64(self.terrain_log_size as u64);
    }

    /// Get all log sizes as a vector.
    pub fn log_sizes(&self) -> Vec<u32> {
        vec![
            self.cpu_log_size,
            self.memory_log_size,
            self.display_log_size,
            self.terrain_log_size,
        ]
    }
}

/// Interaction claim for LogUp sums.
///
/// LogUp balance invariant:
/// - memory_sum: production from memory table
/// - display_sum: production from display table
/// - terrain_sum: production from terrain table
/// - cpu_sum: consumption = -(memory_sum + display_sum + terrain_sum)
///
/// Total: memory_sum + display_sum + terrain_sum + cpu_sum = 0
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Worms8InteractionClaim {
    /// Claimed sum for memory production.
    pub memory_sum: (i64, i64, i64, i64),
    /// Claimed sum for display production.
    pub display_sum: (i64, i64, i64, i64),
    /// Claimed sum for terrain production.
    pub terrain_sum: (i64, i64, i64, i64),
    /// Claimed sum for CPU consumption.
    pub cpu_sum: (i64, i64, i64, i64),
    /// Log sizes for interaction traces.
    pub log_sizes: Vec<u32>,
}

impl Worms8InteractionClaim {
    /// Create a new interaction claim from QM31 sums.
    pub fn new(
        memory_sum: QM31,
        display_sum: QM31,
        terrain_sum: QM31,
        cpu_sum: QM31,
        log_sizes: Vec<u32>,
    ) -> Self {
        Self {
            memory_sum: qm31_to_tuple(memory_sum),
            display_sum: qm31_to_tuple(display_sum),
            terrain_sum: qm31_to_tuple(terrain_sum),
            cpu_sum: qm31_to_tuple(cpu_sum),
            log_sizes,
        }
    }

    /// Mix interaction claim into the Fiat-Shamir channel.
    pub fn mix_into(&self, channel: &mut Channel) {
        use stwo::core::channel::Channel as ChannelTrait;
        channel.mix_felts(&[self.memory_sum_qm31()]);
        channel.mix_felts(&[self.display_sum_qm31()]);
        channel.mix_felts(&[self.terrain_sum_qm31()]);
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

    /// Get terrain sum as QM31.
    pub fn terrain_sum_qm31(&self) -> QM31 {
        tuple_to_qm31(self.terrain_sum)
    }

    /// Get CPU consumption sum as QM31.
    pub fn cpu_sum_qm31(&self) -> QM31 {
        tuple_to_qm31(self.cpu_sum)
    }

    /// Get total sum (should be zero for valid proof).
    pub fn total_sum(&self) -> QM31 {
        self.memory_sum_qm31()
            + self.display_sum_qm31()
            + self.terrain_sum_qm31()
            + self.cpu_sum_qm31()
    }
}

impl Default for Worms8InteractionClaim {
    fn default() -> Self {
        Self {
            memory_sum: (0, 0, 0, 0),
            display_sum: (0, 0, 0, 0),
            terrain_sum: (0, 0, 0, 0),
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

/// The complete WORMS-8 proof bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Worms8Proof {
    /// Public data (inputs/outputs).
    pub public_data: Worms8PublicData,
    /// Component size claims.
    pub claim: Worms8Claim,
    /// Interaction claims for LogUp.
    pub interaction_claim: Worms8InteractionClaim,
    /// Serialized STARK proof.
    pub stark_proof_bytes: Vec<u8>,
    /// Proof of work nonce.
    pub pow_nonce: u64,
}

/// Public data for an epoch proof (extends Worms8PublicData with epoch context).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpochPublicData {
    /// Epoch identifier (0 = genesis).
    pub epoch_id: u32,
    /// Starting turn number for this epoch.
    pub start_turn: u32,
    /// Ending turn number for this epoch.
    pub end_turn: u32,
    /// Hash of game state at epoch start.
    pub start_state_hash: [u8; 32],
    /// Hash of game state at epoch end.
    pub end_state_hash: [u8; 32],
    /// Hash of the previous epoch's proof (all zeros for genesis).
    pub prev_proof_hash: [u8; 32],
    /// Merkle root of all inputs during this epoch.
    pub input_commitment: [u8; 32],
    /// Base public data (CPU state, register values, etc.).
    pub base: Worms8PublicData,
}

impl EpochPublicData {
    /// Check if this is the genesis epoch.
    pub fn is_genesis(&self) -> bool {
        self.epoch_id == 0
    }

    /// Mix epoch public data into the Fiat-Shamir channel.
    pub fn mix_into(&self, channel: &mut Channel) {
        use stwo::core::channel::Channel as ChannelTrait;

        // Epoch-specific data
        channel.mix_u64(self.epoch_id as u64);
        channel.mix_u64(self.start_turn as u64);
        channel.mix_u64(self.end_turn as u64);

        // State hashes
        for chunk in self.start_state_hash.chunks(8) {
            let mut bytes = [0u8; 8];
            bytes[..chunk.len()].copy_from_slice(chunk);
            channel.mix_u64(u64::from_le_bytes(bytes));
        }
        for chunk in self.end_state_hash.chunks(8) {
            let mut bytes = [0u8; 8];
            bytes[..chunk.len()].copy_from_slice(chunk);
            channel.mix_u64(u64::from_le_bytes(bytes));
        }

        // Previous proof hash (for chain linkage)
        for chunk in self.prev_proof_hash.chunks(8) {
            let mut bytes = [0u8; 8];
            bytes[..chunk.len()].copy_from_slice(chunk);
            channel.mix_u64(u64::from_le_bytes(bytes));
        }

        // Input commitment
        for chunk in self.input_commitment.chunks(8) {
            let mut bytes = [0u8; 8];
            bytes[..chunk.len()].copy_from_slice(chunk);
            channel.mix_u64(u64::from_le_bytes(bytes));
        }

        // Mix base public data
        self.base.mix_into(channel);
    }

    /// Compute the epoch's commitment hash (for proof chaining).
    pub fn commitment_hash(&self) -> [u8; 32] {
        use blake2::{Blake2s256, Digest};

        let mut hasher = Blake2s256::new();
        hasher.update(&self.epoch_id.to_le_bytes());
        hasher.update(&self.start_turn.to_le_bytes());
        hasher.update(&self.end_turn.to_le_bytes());
        hasher.update(&self.start_state_hash);
        hasher.update(&self.end_state_hash);
        hasher.update(&self.prev_proof_hash);
        hasher.update(&self.input_commitment);
        hasher.update(&self.base.rom_commitment);
        hasher.update(&self.base.num_steps.to_le_bytes());

        hasher.finalize().into()
    }
}

/// An epoch proof bundle containing all data needed for verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpochProof {
    /// Epoch-specific public data.
    pub epoch_data: EpochPublicData,
    /// Component size claims.
    pub claim: Worms8Claim,
    /// Interaction claims for LogUp.
    pub interaction_claim: Worms8InteractionClaim,
    /// Serialized STARK proof.
    pub stark_proof_bytes: Vec<u8>,
    /// Proof of work nonce.
    pub pow_nonce: u64,
}

impl EpochProof {
    /// Compute this proof's hash (used as prev_proof_hash in the next epoch).
    pub fn proof_hash(&self) -> [u8; 32] {
        use blake2::{Blake2s256, Digest};

        let mut hasher = Blake2s256::new();
        hasher.update(&self.epoch_data.commitment_hash());
        hasher.update(&self.stark_proof_bytes);
        hasher.update(&self.pow_nonce.to_le_bytes());

        hasher.finalize().into()
    }
}

/// Error type for WORMS-8 proving/verification.
#[derive(Debug, thiserror::Error)]
pub enum Worms8ProverError {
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

#[cfg(test)]
mod tests {
    use super::*;
    use num_traits::Zero;

    #[test]
    fn test_address_space_conversion() {
        assert_eq!(M31::from(AddressSpace::Register as u32), AddressSpace::Register.into());
        assert_eq!(M31::from(AddressSpace::Memory as u32), AddressSpace::Memory.into());
        assert_eq!(M31::from(AddressSpace::Display as u32), AddressSpace::Display.into());
        assert_eq!(M31::from(AddressSpace::Terrain as u32), AddressSpace::Terrain.into());
    }

    #[test]
    fn test_terrain_op_type_conversion() {
        assert_eq!(M31::from(0u32), TerrainOpType::Explode.into());
        assert_eq!(M31::from(1u32), TerrainOpType::Collapse.into());
    }

    #[test]
    fn test_interaction_claim_default() {
        let claim = Worms8InteractionClaim::default();
        assert!(claim.total_sum().is_zero());
    }

    #[test]
    fn test_claim_log_sizes() {
        let claim = Worms8Claim {
            cpu_log_size: 10,
            memory_log_size: 12,
            display_log_size: 14,
            terrain_log_size: 8,
        };
        assert_eq!(claim.log_sizes(), vec![10, 12, 14, 8]);
    }
}
