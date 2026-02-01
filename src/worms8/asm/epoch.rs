//! Epoch-Based Proving for WORMS-8
//!
//! This module implements incremental proving where game execution is split into
//! epochs. Each epoch proves a portion of the game and can verify the previous
//! epoch's proof, creating a proof chain.
//!
//! # Epoch Structure
//!
//! ```text
//! ┌─────────────┐     ┌─────────────┐     ┌─────────────┐
//! │  Epoch 0    │────▶│  Epoch 1    │────▶│  Epoch 2    │
//! │  (Genesis)  │     │  (Turns 1-N)│     │  (Turns N+1)│
//! └─────────────┘     └─────────────┘     └─────────────┘
//!       │                   │                   │
//!       ▼                   ▼                   ▼
//!    Proof_0             Proof_1             Proof_2
//! ```
//!
//! # Verification Chain
//!
//! Each epoch (except genesis) includes a verification step that checks the
//! previous epoch's proof. This is done through VM instructions that:
//!
//! 1. Hash the previous state
//! 2. Compare against the committed end state of the previous epoch
//! 3. Only proceed if verification passes
//!
//! # Usage
//!
//! ```ignore
//! let config = EpochConfig {
//!     turns_per_epoch: 4,
//!     max_instructions_per_epoch: 500_000,
//! };
//!
//! let mut manager = EpochManager::new(config);
//!
//! // Start game
//! manager.begin_epoch(initial_state_hash);
//!
//! // ... execute game turns ...
//!
//! // End epoch and get proof data
//! let epoch_data = manager.end_epoch(final_state_hash, instruction_count);
//!
//! // Start next epoch, linking to previous
//! manager.begin_epoch(new_state_hash);
//! ```

use std::collections::VecDeque;

/// Configuration for epoch-based proving
#[derive(Clone, Debug)]
pub struct EpochConfig {
    /// Number of turns per epoch (0 = no turn limit, use instruction limit)
    pub turns_per_epoch: u32,
    /// Maximum VM instructions per epoch (0 = no limit, use turn limit)
    pub max_instructions_per_epoch: u64,
    /// Whether to include input commitments in epoch data
    pub commit_inputs: bool,
    /// Hash function to use (for future extensibility)
    pub hash_algorithm: HashAlgorithm,
}

impl Default for EpochConfig {
    fn default() -> Self {
        Self {
            turns_per_epoch: 4,
            max_instructions_per_epoch: 500_000,
            commit_inputs: true,
            hash_algorithm: HashAlgorithm::Blake2s,
        }
    }
}

/// Hash algorithm selection
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HashAlgorithm {
    #[default]
    Blake2s,
    Poseidon, // For future ZK-friendly hashing
}

/// Data for a single epoch
#[derive(Clone, Debug)]
pub struct Epoch {
    /// Epoch identifier (0 = genesis)
    pub epoch_id: u32,
    /// Hash of game state at epoch start
    pub start_state_hash: [u8; 32],
    /// Hash of game state at epoch end
    pub end_state_hash: [u8; 32],
    /// Merkle root of all inputs during this epoch
    pub input_commitment: [u8; 32],
    /// Number of VM instructions executed
    pub instruction_count: u64,
    /// Number of game turns in this epoch
    pub turn_count: u32,
    /// Hash of the previous epoch's proof (all zeros for genesis)
    pub prev_proof_hash: [u8; 32],
    /// Starting turn number
    pub start_turn: u32,
    /// Ending turn number
    pub end_turn: u32,
}

impl Epoch {
    /// Create a genesis epoch (first epoch, no previous proof)
    pub fn genesis(_seed: u32, initial_state_hash: [u8; 32]) -> Self {
        Self {
            epoch_id: 0,
            start_state_hash: initial_state_hash,
            end_state_hash: [0u8; 32], // Will be set when epoch ends
            input_commitment: [0u8; 32],
            instruction_count: 0,
            turn_count: 0,
            prev_proof_hash: [0u8; 32], // No previous proof for genesis
            start_turn: 0,
            end_turn: 0,
        }
    }

    /// Check if this is the genesis epoch
    pub fn is_genesis(&self) -> bool {
        self.epoch_id == 0
    }

    /// Compute the epoch's commitment hash (for proof linking)
    pub fn commitment_hash(&self) -> [u8; 32] {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        // Simple hash for now - would use Blake2s in production
        let mut hasher = DefaultHasher::new();
        self.epoch_id.hash(&mut hasher);
        self.start_state_hash.hash(&mut hasher);
        self.end_state_hash.hash(&mut hasher);
        self.input_commitment.hash(&mut hasher);
        self.instruction_count.hash(&mut hasher);
        self.prev_proof_hash.hash(&mut hasher);

        let hash = hasher.finish();
        let mut result = [0u8; 32];
        result[0..8].copy_from_slice(&hash.to_le_bytes());
        result
    }
}

/// Input event recorded during epoch
#[derive(Clone, Debug)]
pub struct EpochInput {
    /// Frame number within epoch
    pub frame: u32,
    /// Key mask (16 bits, one per CHIP-8 key)
    pub key_mask: u16,
    /// Additional input data (weapon selection, etc.)
    pub extra: u8,
}

/// Manages epoch lifecycle and proof chain
#[derive(Clone, Debug)]
pub struct EpochManager {
    /// Configuration
    pub config: EpochConfig,
    /// Current epoch (if in progress)
    current_epoch: Option<Epoch>,
    /// Completed epochs
    completed_epochs: VecDeque<Epoch>,
    /// Inputs for current epoch
    current_inputs: Vec<EpochInput>,
    /// Current instruction count within epoch
    current_instructions: u64,
    /// Current turn count within epoch
    current_turns: u32,
    /// Global turn counter
    global_turn: u32,
}

impl EpochManager {
    /// Create a new epoch manager
    pub fn new(config: EpochConfig) -> Self {
        Self {
            config,
            current_epoch: None,
            completed_epochs: VecDeque::new(),
            current_inputs: Vec::new(),
            current_instructions: 0,
            current_turns: 0,
            global_turn: 0,
        }
    }

    /// Begin a new epoch
    ///
    /// If this is not the first epoch, it links to the previous epoch's proof.
    pub fn begin_epoch(&mut self, state_hash: [u8; 32]) {
        let epoch_id = self
            .completed_epochs
            .back()
            .map(|e| e.epoch_id + 1)
            .unwrap_or(0);

        let prev_proof_hash = self
            .completed_epochs
            .back()
            .map(|e| e.commitment_hash())
            .unwrap_or([0u8; 32]);

        self.current_epoch = Some(Epoch {
            epoch_id,
            start_state_hash: state_hash,
            end_state_hash: [0u8; 32],
            input_commitment: [0u8; 32],
            instruction_count: 0,
            turn_count: 0,
            prev_proof_hash,
            start_turn: self.global_turn,
            end_turn: self.global_turn,
        });

        self.current_inputs.clear();
        self.current_instructions = 0;
        self.current_turns = 0;
    }

    /// Record an input event
    pub fn record_input(&mut self, frame: u32, key_mask: u16, extra: u8) {
        self.current_inputs.push(EpochInput {
            frame,
            key_mask,
            extra,
        });
    }

    /// Record instruction execution
    pub fn record_instruction(&mut self) {
        self.current_instructions += 1;
    }

    /// Record multiple instructions
    pub fn record_instructions(&mut self, count: u64) {
        self.current_instructions += count;
    }

    /// Record a turn completion
    pub fn record_turn(&mut self) {
        self.current_turns += 1;
        self.global_turn += 1;
    }

    /// Check if the current epoch should end based on configuration
    pub fn should_end_epoch(&self) -> bool {
        if self.current_epoch.is_none() {
            return false;
        }

        // Check turn limit
        if self.config.turns_per_epoch > 0 && self.current_turns >= self.config.turns_per_epoch {
            return true;
        }

        // Check instruction limit
        if self.config.max_instructions_per_epoch > 0
            && self.current_instructions >= self.config.max_instructions_per_epoch
        {
            return true;
        }

        false
    }

    /// End the current epoch and return its data
    pub fn end_epoch(&mut self, final_state_hash: [u8; 32]) -> Option<Epoch> {
        let mut epoch = self.current_epoch.take()?;

        epoch.end_state_hash = final_state_hash;
        epoch.instruction_count = self.current_instructions;
        epoch.turn_count = self.current_turns;
        epoch.end_turn = self.global_turn;

        // Compute input commitment
        if self.config.commit_inputs {
            epoch.input_commitment = self.compute_input_commitment();
        }

        self.completed_epochs.push_back(epoch.clone());

        Some(epoch)
    }

    /// Compute merkle root of inputs
    fn compute_input_commitment(&self) -> [u8; 32] {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        for input in &self.current_inputs {
            input.frame.hash(&mut hasher);
            input.key_mask.hash(&mut hasher);
            input.extra.hash(&mut hasher);
        }

        let hash = hasher.finish();
        let mut result = [0u8; 32];
        result[0..8].copy_from_slice(&hash.to_le_bytes());
        result
    }

    /// Get the current epoch (if in progress)
    pub fn current_epoch(&self) -> Option<&Epoch> {
        self.current_epoch.as_ref()
    }

    /// Get all completed epochs
    pub fn completed_epochs(&self) -> &VecDeque<Epoch> {
        &self.completed_epochs
    }

    /// Get the latest completed epoch
    pub fn latest_epoch(&self) -> Option<&Epoch> {
        self.completed_epochs.back()
    }

    /// Get epoch by ID
    pub fn get_epoch(&self, id: u32) -> Option<&Epoch> {
        self.completed_epochs.iter().find(|e| e.epoch_id == id)
    }

    /// Verify the epoch chain is valid (each epoch links to the previous)
    pub fn verify_chain(&self) -> bool {
        let mut prev_hash = [0u8; 32];

        for epoch in &self.completed_epochs {
            if epoch.prev_proof_hash != prev_hash {
                return false;
            }
            prev_hash = epoch.commitment_hash();
        }

        true
    }

    /// Get total instructions across all epochs
    pub fn total_instructions(&self) -> u64 {
        self.completed_epochs
            .iter()
            .map(|e| e.instruction_count)
            .sum::<u64>()
            + self.current_instructions
    }

    /// Get total turns across all epochs
    pub fn total_turns(&self) -> u32 {
        self.global_turn
    }

    /// Reset the manager (for new game)
    pub fn reset(&mut self) {
        self.current_epoch = None;
        self.completed_epochs.clear();
        self.current_inputs.clear();
        self.current_instructions = 0;
        self.current_turns = 0;
        self.global_turn = 0;
    }
}

impl Default for EpochManager {
    fn default() -> Self {
        Self::new(EpochConfig::default())
    }
}

/// State hash computation for epoch boundaries
#[allow(dead_code)]
pub mod state_hash {

    /// Compute a hash of the game state for epoch boundaries
    ///
    /// This should include all game-critical state:
    /// - Worm positions, health, states
    /// - Projectile states
    /// - Terrain (or terrain hash)
    /// - Turn number, phase, etc.
    pub fn compute_game_state_hash(
        worms: &[u8],
        projectiles: &[u8],
        terrain_hash: [u8; 32],
        turn: u32,
        phase: u16,
        wind: i16,
    ) -> [u8; 32] {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();

        // Hash worm data
        worms.hash(&mut hasher);

        // Hash projectile data
        projectiles.hash(&mut hasher);

        // Include terrain hash
        terrain_hash.hash(&mut hasher);

        // Game metadata
        turn.hash(&mut hasher);
        phase.hash(&mut hasher);
        wind.hash(&mut hasher);

        let hash = hasher.finish();
        let mut result = [0u8; 32];
        result[0..8].copy_from_slice(&hash.to_le_bytes());

        // In production, use Blake2s for full 32-byte hash
        result
    }

    /// Compute terrain hash (for large terrain data)
    pub fn compute_terrain_hash(terrain: &[bool]) -> [u8; 32] {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        for chunk in terrain.chunks(64) {
            let mut bits = 0u64;
            for (i, &solid) in chunk.iter().enumerate() {
                if solid {
                    bits |= 1 << i;
                }
            }
            bits.hash(&mut hasher);
        }

        let hash = hasher.finish();
        let mut result = [0u8; 32];
        result[0..8].copy_from_slice(&hash.to_le_bytes());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{EpochConfig, EpochManager};

    #[test]
    fn test_epoch_lifecycle() {
        let config = EpochConfig {
            turns_per_epoch: 2,
            max_instructions_per_epoch: 0,
            ..Default::default()
        };

        let mut manager = EpochManager::new(config);

        // Start first epoch
        let initial_hash = [1u8; 32];
        manager.begin_epoch(initial_hash);

        assert!(manager.current_epoch().is_some());
        assert_eq!(manager.current_epoch().unwrap().epoch_id, 0);
        assert!(manager.current_epoch().unwrap().is_genesis());

        // Record some activity
        manager.record_input(0, 0x0001, 0);
        manager.record_instructions(1000);
        manager.record_turn();

        assert!(!manager.should_end_epoch()); // Only 1 turn

        manager.record_turn();
        assert!(manager.should_end_epoch()); // 2 turns = limit

        // End epoch
        let end_hash = [2u8; 32];
        let epoch0 = manager.end_epoch(end_hash).unwrap();

        assert_eq!(epoch0.epoch_id, 0);
        assert_eq!(epoch0.start_state_hash, initial_hash);
        assert_eq!(epoch0.end_state_hash, end_hash);
        assert_eq!(epoch0.turn_count, 2);
        assert_eq!(epoch0.instruction_count, 1000);

        // Start second epoch
        manager.begin_epoch(end_hash);

        assert_eq!(manager.current_epoch().unwrap().epoch_id, 1);
        assert!(!manager.current_epoch().unwrap().is_genesis());
        assert_eq!(
            manager.current_epoch().unwrap().prev_proof_hash,
            epoch0.commitment_hash()
        );
    }

    #[test]
    fn test_chain_verification() {
        let mut manager = EpochManager::new(EpochConfig::default());

        // Create a valid chain
        manager.begin_epoch([1u8; 32]);
        manager.record_turn();
        manager.end_epoch([2u8; 32]);

        manager.begin_epoch([2u8; 32]);
        manager.record_turn();
        manager.end_epoch([3u8; 32]);

        assert!(manager.verify_chain());
    }

    #[test]
    fn test_instruction_limit() {
        let config = EpochConfig {
            turns_per_epoch: 0,
            max_instructions_per_epoch: 100,
            ..Default::default()
        };

        let mut manager = EpochManager::new(config);
        manager.begin_epoch([0u8; 32]);

        manager.record_instructions(50);
        assert!(!manager.should_end_epoch());

        manager.record_instructions(50);
        assert!(manager.should_end_epoch());
    }
}
