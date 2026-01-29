//! STWO AIR scaffold.
//!
//! This module is intentionally minimal: it shows where and how you would express
//! CHIP-8 transition constraints using `stwo-constraint-framework`.
//!
//! A complete zkVM needs:
//! - A fixed trace column layout (CPU state, decode bits, memory interactions, display interactions, ...)
//! - AIR constraints for each instruction, plus permutation/lookup arguments for memory.
//! - Proving/verification harness wiring these components into STWO.
//!
//! The rest of this crate (emulator + trace + native verifier) is designed so that
//! you can incrementally replace the native verifier with AIR constraints.

use stwo_constraint_framework::{EvalAtRow, FrameworkEval};

/// Placeholder AIR for CHIP-8.
///
/// For now, this implements the `FrameworkEval` trait but does not emit constraints.
/// It is meant as a starting point; fill in `evaluate` with real constraints and then
/// hook this into STWO's proving pipeline.
#[derive(Clone, Debug)]
pub struct Chip8Air {
    pub log_size: u32,
}

impl Chip8Air {
    pub fn new(log_size: u32) -> Self {
        Self { log_size }
    }
}

impl FrameworkEval for Chip8Air {
    fn log_size(&self) -> u32 {
        self.log_size
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        // Conservative default; tune once real constraints are implemented.
        self.log_size + 1
    }

    fn evaluate<E: EvalAtRow>(&self, eval: E) -> E {
        // TODO: Build constraints here.
        //
        // You will typically:
        //  - Configure the trace mask to include the columns and row offsets you need.
        //  - Read current/next state values from `eval.trace_mask()`.
        //  - Add transition constraints with `eval.add_constraint(...)` (base field)
        //    and `eval.add_constraint_extension(...)` (extension field).
        //  - Use `eval.evaluate_logup()` to add lookup/permutation arguments for memory.
        eval
    }
}
