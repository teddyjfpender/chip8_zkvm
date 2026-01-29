//! Memory component: memory access consistency via LogUp.
//!
//! This component verifies that all memory accesses are consistent:
//! - Reads return the most recent written value
//! - Sorted by (address, clock) for efficient LogUp

use crate::prover::relations::LookupElements;

/// Memory constraint definitions.
pub struct MemoryConstraints {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
}

impl MemoryConstraints {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self { log_size, lookup_elements }
    }

    pub fn n_constraints(&self) -> usize {
        // Boolean: 1 (is_write)
        // Address space: 1
        // Read consistency: 1
        3
    }

    pub fn max_constraint_degree(&self) -> u32 {
        self.log_size + 1
    }
}

/// Constraint definitions for memory consistency.
pub mod constraints {
    //! Memory constraint specification.
    //!
    //! # Boolean Constraints
    //!
    //! - is_write * (is_write - 1) = 0
    //!
    //! # Sorting Constraint
    //!
    //! Memory trace must be sorted by (addr_space, addr, clk).
    //! For consecutive rows with same address:
    //! - next_prev_clk = clk
    //! - next_prev_value = value
    //!
    //! # Read Consistency
    //!
    //! When is_write = 0 (read):
    //! - value = prev_value (reads return last written value)
    //!
    //! # Address Space Constraint
    //!
    //! addr_space ∈ {0, 1, 2}:
    //! - addr_space * (addr_space - 1) * (addr_space - 2) = 0
    //!
    //! # LogUp Constraint
    //!
    //! Memory trace produces (+1) for each row.
    //! Balanced by CPU trace consuming (-1) for each memory op.
}
