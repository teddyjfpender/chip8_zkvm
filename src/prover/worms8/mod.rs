//! WORMS-8 prover module - STARK proofs for WORMS-8 VM execution.
//!
//! This module extends the CHIP-8 prover to support WORMS-8:
//! - 128KB memory address space
//! - 320x200 display with 8-bit color
//! - Extended registers (X0-X3, ACC, FLAGS)
//! - Terrain operations (EXPLODE, COLLAPSE, TSAMPLE)
//!
//! Architecture follows the stark-v pattern:
//! - Columnar trace format
//! - LogUp permutation arguments for consistency
//! - FrameworkEval components with shared TraceLocationAllocator
//!
//! Components:
//! - CPU: 113 columns, decode + transition constraints (includes TURN_NUMBER)
//! - Memory: 9 columns, read consistency + LogUp
//! - Display: 7 columns, pixel operations + LogUp
//! - Terrain: 9 columns, terrain operations + LogUp
//!
//! # Incremental Proving
//!
//! This module supports epoch-based incremental proving where game execution
//! is split into epochs. Each epoch proves a portion of the game and links
//! to the previous epoch's proof, creating a verifiable proof chain.
//!
//! ```text
//! ┌─────────────┐     ┌─────────────┐     ┌─────────────┐
//! │  Epoch 0    │────▶│  Epoch 1    │────▶│  Epoch 2    │
//! │  (Genesis)  │     │  (Turns 1-N)│     │  (Turns N+1)│
//! └─────────────┘     └─────────────┘     └─────────────┘
//! ```
//!
//! See [`incremental::IncrementalProver`] for the orchestration layer.

pub mod columns;
pub mod components;
pub mod game_state;
pub mod incremental;
pub mod interaction;
pub mod profiling;
pub mod prove;
pub mod relations;
pub mod trace_gen;
pub mod types;
pub mod verify;

// Re-exports for convenience
pub use columns::{cpu as cpu_columns, display as display_columns, memory as memory_columns, terrain as terrain_columns};
pub use components::Worms8Components;
pub use prove::{prove_epoch, prove_execution};
pub use relations::Worms8LookupElements;
pub use trace_gen::{create_claim, generate_epoch_traces, generate_traces, Worms8RawTraces};
pub use types::{
    AddressSpace, DisplayOpType, EpochProof, EpochPublicData, TerrainOpType, Worms8Claim,
    Worms8InteractionClaim, Worms8Proof, Worms8ProverError, Worms8PublicData,
};
pub use verify::{verify_epoch_proof, verify_proof};
pub use incremental::IncrementalProver;
