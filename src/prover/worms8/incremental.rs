//! Incremental Prover for WORMS-8 epoch-based proving.
//!
//! This module provides the `IncrementalProver` that orchestrates epoch-based
//! incremental proving. It manages the epoch lifecycle, generates proofs for
//! each epoch, and maintains the proof chain.
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                   IncrementalProver                         │
//! ├─────────────────────────────────────────────────────────────┤
//! │  epoch_manager: EpochManager  - Tracks turns and boundaries │
//! │  proofs: Vec<EpochProof>      - Completed epoch proofs      │
//! │  rom: Vec<u8>                 - Game ROM for verification   │
//! └─────────────────────────────────────────────────────────────┘
//!                              │
//!                              ▼
//! ┌─────────────────────────────────────────────────────────────┐
//! │  Proof Chain:                                               │
//! │                                                             │
//! │  [Genesis]──▶[Epoch 1]──▶[Epoch 2]──▶ ...                  │
//! │      │           │           │                              │
//! │      ▼           ▼           ▼                              │
//! │   Proof_0     Proof_1     Proof_2                          │
//! └─────────────────────────────────────────────────────────────┘
//! ```
//!
//! # Usage
//!
//! ```ignore
//! use worms8::prover::incremental::IncrementalProver;
//!
//! let mut prover = IncrementalProver::new(rom.clone());
//!
//! // Start the game epoch
//! prover.begin_epoch(initial_state_hash);
//!
//! // ... execute game turns, record to trace ...
//!
//! // When epoch boundary is reached:
//! let epoch = prover.end_epoch(final_state_hash);
//! let proof = prover.prove_epoch(&trace, &epoch)?;
//!
//! // Verify the chain
//! prover.verify_chain()?;
//! ```

use crate::worms8::asm::{Epoch, EpochConfig, EpochManager};
use crate::worms8::trace::Trace as Worms8Trace;

use super::prove::prove_epoch;
use super::types::{EpochProof, Worms8ProverError};
use super::verify::verify_epoch_proof;

/// Orchestrates incremental proving of game epochs.
///
/// The `IncrementalProver` manages:
/// - Epoch lifecycle through the embedded `EpochManager`
/// - Generation of proofs for each completed epoch
/// - Verification of the proof chain
pub struct IncrementalProver {
    /// Epoch manager for tracking turn boundaries and state hashes.
    pub epoch_manager: EpochManager,
    /// Completed epoch proofs in order.
    pub proofs: Vec<EpochProof>,
    /// ROM bytes for verification.
    rom: Vec<u8>,
}

impl IncrementalProver {
    /// Create a new incremental prover with the given ROM.
    pub fn new(rom: Vec<u8>) -> Self {
        Self {
            epoch_manager: EpochManager::default(),
            proofs: Vec::new(),
            rom,
        }
    }

    /// Create a new incremental prover with custom epoch configuration.
    pub fn with_config(rom: Vec<u8>, config: EpochConfig) -> Self {
        Self {
            epoch_manager: EpochManager::new(config),
            proofs: Vec::new(),
            rom,
        }
    }

    /// Begin a new epoch.
    ///
    /// This should be called at the start of each epoch with the current
    /// game state hash.
    pub fn begin_epoch(&mut self, state_hash: [u8; 32]) {
        self.epoch_manager.begin_epoch(state_hash);
    }

    /// Record an input event during the current epoch.
    pub fn record_input(&mut self, frame: u32, key_mask: u16, extra: u8) {
        self.epoch_manager.record_input(frame, key_mask, extra);
    }

    /// Record instruction execution.
    pub fn record_instruction(&mut self) {
        self.epoch_manager.record_instruction();
    }

    /// Record multiple instructions.
    pub fn record_instructions(&mut self, count: u64) {
        self.epoch_manager.record_instructions(count);
    }

    /// Record a turn completion.
    pub fn record_turn(&mut self) {
        self.epoch_manager.record_turn();
    }

    /// Check if the current epoch should end based on configuration.
    pub fn should_end_epoch(&self) -> bool {
        self.epoch_manager.should_end_epoch()
    }

    /// End the current epoch and return its data.
    ///
    /// The returned `Epoch` should be passed to `prove_epoch` to generate
    /// the proof.
    pub fn end_epoch(&mut self, final_state_hash: [u8; 32]) -> Option<Epoch> {
        self.epoch_manager.end_epoch(final_state_hash)
    }

    /// Generate a proof for an epoch.
    ///
    /// This filters the trace to the epoch's turn range, generates the
    /// STARK proof, and stores it in the proof chain.
    ///
    /// # Arguments
    /// * `trace` - Full execution trace
    /// * `epoch` - Epoch data from `end_epoch`
    ///
    /// # Returns
    /// The generated `EpochProof`, which is also stored internally.
    pub fn prove_epoch(
        &mut self,
        trace: &Worms8Trace,
        epoch: &Epoch,
    ) -> Result<EpochProof, Worms8ProverError> {
        let proof = prove_epoch(trace, &self.rom, epoch)?;
        self.proofs.push(proof.clone());
        Ok(proof)
    }

    /// Verify the entire proof chain.
    ///
    /// This verifies each proof and checks that the chain linkage is valid
    /// (each proof correctly references the previous proof's hash and
    /// maintains state continuity).
    pub fn verify_chain(&self) -> Result<(), Worms8ProverError> {
        let mut prev_proof: Option<&EpochProof> = None;

        for proof in &self.proofs {
            verify_epoch_proof(proof, &self.rom, prev_proof)?;
            prev_proof = Some(proof);
        }

        Ok(())
    }

    /// Verify a single epoch proof against its predecessor.
    ///
    /// For genesis epochs, pass `None` for `prev_proof`.
    pub fn verify_single(
        &self,
        proof: &EpochProof,
        prev_proof: Option<&EpochProof>,
    ) -> Result<(), Worms8ProverError> {
        verify_epoch_proof(proof, &self.rom, prev_proof)
    }

    /// Get the latest proof in the chain.
    pub fn latest_proof(&self) -> Option<&EpochProof> {
        self.proofs.last()
    }

    /// Get a proof by epoch ID.
    pub fn get_proof(&self, epoch_id: u32) -> Option<&EpochProof> {
        self.proofs
            .iter()
            .find(|p| p.epoch_data.epoch_id == epoch_id)
    }

    /// Get the number of completed proofs.
    pub fn proof_count(&self) -> usize {
        self.proofs.len()
    }

    /// Check if a genesis proof exists.
    pub fn has_genesis(&self) -> bool {
        self.proofs.first().map_or(false, |p| p.epoch_data.is_genesis())
    }

    /// Get total instructions across all epochs.
    pub fn total_instructions(&self) -> u64 {
        self.epoch_manager.total_instructions()
    }

    /// Get total turns across all epochs.
    pub fn total_turns(&self) -> u32 {
        self.epoch_manager.total_turns()
    }

    /// Reset the prover for a new game.
    pub fn reset(&mut self) {
        self.epoch_manager.reset();
        self.proofs.clear();
    }

    /// Get access to the underlying epoch manager.
    pub fn epoch_manager(&self) -> &EpochManager {
        &self.epoch_manager
    }

    /// Get mutable access to the underlying epoch manager.
    pub fn epoch_manager_mut(&mut self) -> &mut EpochManager {
        &mut self.epoch_manager
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worms8::asm::EpochConfig;

    #[test]
    fn test_incremental_prover_new() {
        let rom = vec![0x60, 0x05, 0x12, 0x00];
        let prover = IncrementalProver::new(rom.clone());

        assert!(prover.proofs.is_empty());
        assert_eq!(prover.proof_count(), 0);
        assert!(!prover.has_genesis());
    }

    #[test]
    fn test_incremental_prover_with_config() {
        let rom = vec![0x60, 0x05];
        let config = EpochConfig {
            turns_per_epoch: 8,
            max_instructions_per_epoch: 1_000_000,
            ..Default::default()
        };

        let prover = IncrementalProver::with_config(rom, config);
        assert_eq!(prover.epoch_manager.config.turns_per_epoch, 8);
    }

    #[test]
    fn test_epoch_lifecycle() {
        let rom = vec![0x60, 0x05];
        let mut prover = IncrementalProver::new(rom);

        // Begin epoch
        prover.begin_epoch([1u8; 32]);
        assert!(prover.epoch_manager.current_epoch().is_some());

        // Record activity
        prover.record_instructions(100);
        prover.record_turn();

        assert_eq!(prover.total_turns(), 1);
        assert_eq!(prover.total_instructions(), 100);

        // End epoch
        let epoch = prover.end_epoch([2u8; 32]);
        assert!(epoch.is_some());

        let epoch = epoch.unwrap();
        assert_eq!(epoch.epoch_id, 0);
        assert!(epoch.is_genesis());
    }

    #[test]
    fn test_reset() {
        let rom = vec![0x60, 0x05];
        let mut prover = IncrementalProver::new(rom);

        prover.begin_epoch([1u8; 32]);
        prover.record_turn();
        prover.end_epoch([2u8; 32]);

        assert_eq!(prover.total_turns(), 1);

        prover.reset();

        assert_eq!(prover.total_turns(), 0);
        assert_eq!(prover.proof_count(), 0);
    }

    #[test]
    fn test_verify_chain_empty() {
        let rom = vec![0x60, 0x05];
        let prover = IncrementalProver::new(rom);

        // Empty chain is valid
        assert!(prover.verify_chain().is_ok());
    }
}
