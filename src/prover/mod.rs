//! STWO-based proving system for CHIP-8 execution.
//!
//! This module implements a zero-knowledge proof system for CHIP-8 program execution
//! using the STWO prover framework. The architecture follows the stark-v pattern:
//!
//! 1. **Trace Generation**: Convert VM execution into columnar trace tables
//! 2. **AIR Components**: Define constraints for each opcode family
//! 3. **LogUp Relations**: Memory and display consistency via permutation arguments
//! 4. **Prover/Verifier**: Full proving and verification pipeline

pub mod types;
pub mod columns;
pub mod relations;
pub mod trace_gen;
pub mod interaction;
pub mod components;
pub mod prove;
pub mod verify;

pub use types::*;
pub use prove::prove_execution;
pub use verify::verify_proof;
