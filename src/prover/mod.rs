//! STWO-based proving system for CHIP-8 and WORMS-8 execution.
//!
//! This module implements a zero-knowledge proof system for CHIP-8 and WORMS-8
//! program execution using the STWO prover framework. The architecture follows
//! the stark-v pattern:
//!
//! 1. **Trace Generation**: Convert VM execution into columnar trace tables
//! 2. **AIR Components**: Define constraints for each opcode family
//! 3. **LogUp Relations**: Memory, display, and terrain consistency via permutation arguments
//! 4. **Prover/Verifier**: Full proving and verification pipeline
//!
//! ## CHIP-8 Prover
//!
//! The base prover supports standard CHIP-8 with:
//! - 4KB memory, 64x32 1-bit display
//! - 16 V registers, I register, stack
//!
//! ## WORMS-8 Prover
//!
//! Extended prover for WORMS-8 with:
//! - 128KB memory, 320x200 8-bit display
//! - Extended registers (X0-X3, ACC, FLAGS)
//! - Terrain operations (EXPLODE, COLLAPSE, TSAMPLE)

pub mod types;
pub mod columns;
pub mod relations;
pub mod trace_gen;
pub mod interaction;
pub mod components;
pub mod prove;
pub mod verify;

// WORMS-8 prover module
pub mod worms8;

pub use types::*;
pub use prove::prove_execution;
pub use verify::verify_proof;
