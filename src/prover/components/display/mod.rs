//! Display component: pixel operation consistency via LogUp.
//!
//! This component verifies that all display operations are valid:
//! - Pixel XOR operations toggle correctly
//! - Collision detection is accurate

use crate::prover::relations::LookupElements;

/// Display constraint definitions.
pub struct DisplayConstraints {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
}

impl DisplayConstraints {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self { log_size, lookup_elements }
    }

    pub fn n_constraints(&self) -> usize {
        // Boolean: 3 (prev_value, new_value, collision)
        // XOR: 1
        // Collision: 1
        5
    }

    pub fn max_constraint_degree(&self) -> u32 {
        self.log_size + 1
    }
}

/// Constraint definitions for display operations.
pub mod constraints {
    //! Display constraint specification.
    //!
    //! # Boolean Constraints
    //!
    //! - prev_value * (prev_value - 1) = 0
    //! - new_value * (new_value - 1) = 0
    //! - collision * (collision - 1) = 0
    //!
    //! # XOR Constraint
    //!
    //! new_value = 1 - prev_value (XOR with 1)
    //!
    //! # Collision Constraint
    //!
    //! collision = prev_value (pixel was on and got turned off)
    //!
    //! # Coordinate Range
    //!
    //! - x < 64 (via range check LogUp)
    //! - y < 32 (via range check LogUp)
    //!
    //! # LogUp Constraint
    //!
    //! Display trace produces (+1) for each row.
    //! Balanced by CPU trace consuming (-1) for each pixel op.
}
