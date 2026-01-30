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
//! - CPU: 112 columns, decode + transition constraints
//! - Memory: 9 columns, read consistency + LogUp
//! - Display: 7 columns, pixel operations + LogUp
//! - Terrain: 9 columns, terrain operations + LogUp

pub mod columns;
pub mod components;
pub mod interaction;
pub mod prove;
pub mod relations;
pub mod trace_gen;
pub mod types;
pub mod verify;

// Re-exports for convenience
pub use columns::{cpu as cpu_columns, display as display_columns, memory as memory_columns, terrain as terrain_columns};
pub use components::Worms8Components;
pub use prove::prove_execution;
pub use relations::Worms8LookupElements;
pub use trace_gen::{create_claim, generate_traces, Worms8RawTraces};
pub use types::{
    AddressSpace, DisplayOpType, TerrainOpType, Worms8Claim, Worms8InteractionClaim,
    Worms8Proof, Worms8ProverError, Worms8PublicData,
};
pub use verify::verify_proof;
