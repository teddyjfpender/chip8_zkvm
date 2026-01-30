//! LogUp relation definitions for WORMS-8 memory, display, and terrain consistency.
//!
//! These relations connect the CPU trace to memory, display, and terrain traces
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

// Memory relation: (addr_space, addr, clk, value, is_write)
// Extended to support 128KB address space (17-bit addresses).
relation!(Worms8MemoryRelation, 5);

// Display relation: (clk, x, y, prev_value, new_value)
// Extended for 320x200 resolution with 8-bit color values.
relation!(Worms8DisplayRelation, 5);

// Terrain relation: (clk, op_type, x, y, param1, param2, pixels_affected, material)
// Records terrain operations (explosions, collapses, samples).
relation!(Worms8TerrainRelation, 8);

/// Macro to add a LogUp relation entry in an evaluator.
/// Usage: worms8_add_to_relation!(eval, relation, multiplicity, col1, col2, ...);
#[macro_export]
macro_rules! worms8_add_to_relation {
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
pub struct Worms8LookupElements {
    /// Memory relation for LogUp: (addr_space, addr, clk, value, is_write)
    pub memory: Worms8MemoryRelation,
    /// Display relation for LogUp: (clk, x, y, prev_value, new_value)
    pub display: Worms8DisplayRelation,
    /// Terrain relation for LogUp.
    pub terrain: Worms8TerrainRelation,
}

impl Default for Worms8LookupElements {
    fn default() -> Self {
        Self {
            memory: Worms8MemoryRelation::dummy(),
            display: Worms8DisplayRelation::dummy(),
            terrain: Worms8TerrainRelation::dummy(),
        }
    }
}

impl Worms8LookupElements {
    /// Draw lookup elements from a channel.
    /// This MUST be called at the same point in both prover and verifier
    /// to ensure consistent random elements.
    pub fn draw(channel: &mut impl stwo::core::channel::Channel) -> Self {
        Self {
            memory: Worms8MemoryRelation::draw(channel),
            display: Worms8DisplayRelation::draw(channel),
            terrain: Worms8TerrainRelation::draw(channel),
        }
    }

    /// Create with dummy values for testing.
    pub fn dummy() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stwo::core::channel::Blake2sChannel;

    #[test]
    fn test_lookup_elements_default() {
        let elements = Worms8LookupElements::default();
        // Just verify it creates without panic
        let _ = elements.memory;
        let _ = elements.display;
        let _ = elements.terrain;
    }

    #[test]
    fn test_lookup_elements_draw() {
        let mut channel = Blake2sChannel::default();
        let elements = Worms8LookupElements::draw(&mut channel);
        // Verify all relations were drawn
        let _ = elements.memory;
        let _ = elements.display;
        let _ = elements.terrain;
    }

    #[test]
    fn test_lookup_elements_dummy() {
        let elements = Worms8LookupElements::dummy();
        // Verify dummy creates valid elements
        let _ = elements.memory;
        let _ = elements.display;
        let _ = elements.terrain;
    }
}
