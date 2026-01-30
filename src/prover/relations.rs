//! LogUp relation definitions for memory and display consistency.
//!
//! These relations connect the CPU trace to memory and display traces
//! via permutation arguments (LogUp protocol).
//!
//! Following stark-v pattern: The SAME relation objects are used in both
//! witness generation (combine()) and AIR evaluation (add_to_relation!()).

use stwo_constraint_framework::relation;

// Generate relation types using STWO's macro.
// Each relation wraps LookupElements<N> and provides:
// - draw(channel): Create from random channel elements
// - dummy(): Create with zeros for testing
// - combine(&[values]): Compute LogUp denominator
relation!(MemoryRelation, 5);  // (addr_space, addr, clk, value, is_write)
relation!(DisplayRelation, 5); // (clk, x, y, prev_value, new_value)

/// Macro to add a LogUp relation entry in an evaluator.
/// Usage: add_to_relation!(eval, relation, multiplicity, col1, col2, ...);
///
/// This creates a RelationEntry that will be processed by the framework.
/// The denominator is computed as: relation.combine(&[col1, col2, ...])
#[macro_export]
macro_rules! add_to_relation {
    ($eval:expr, $relation:expr, $multiplicity:expr, $($col:expr),+ $(,)?) => {
        {
            #[allow(clippy::cloned_ref_to_slice_refs)]
            $eval.add_to_relation(stwo_constraint_framework::RelationEntry::new(
                &$relation,
                ($multiplicity).into(),
                &[$($col.clone()),*],
            ))
        }
    };
}

/// Lookup elements drawn from the channel after commitment.
/// Contains the relation types for LogUp verification.
///
/// Following stark-v pattern: These relations are drawn ONCE from the channel
/// and passed to BOTH witness generation AND component evaluators.
#[derive(Clone, Debug)]
pub struct LookupElements {
    /// Memory relation for LogUp: (addr_space, addr, clk, value, is_write)
    pub memory: MemoryRelation,
    /// Display relation for LogUp: (clk, x, y, prev_value, new_value)
    pub display: DisplayRelation,
}

impl Default for LookupElements {
    fn default() -> Self {
        Self {
            memory: MemoryRelation::dummy(),
            display: DisplayRelation::dummy(),
        }
    }
}

impl LookupElements {
    /// Draw lookup elements from a channel.
    /// This MUST be called at the same point in both prover and verifier
    /// to ensure consistent random elements.
    pub fn draw(channel: &mut impl stwo::core::channel::Channel) -> Self {
        Self {
            memory: MemoryRelation::draw(channel),
            display: DisplayRelation::draw(channel),
        }
    }

    /// Create with dummy values for testing.
    pub fn dummy() -> Self {
        Self::default()
    }
}
