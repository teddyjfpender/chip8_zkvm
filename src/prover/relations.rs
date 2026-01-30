//! LogUp relation definitions for memory and display consistency.
//!
//! These relations connect the CPU trace to memory and display traces
//! via permutation arguments (LogUp protocol).

use stwo::core::fields::m31::M31;
use stwo::core::fields::qm31::QM31;
use stwo_constraint_framework::relation;

// Generate relation types using STWO's macro.
// These are used for LogUp lookup verification.
relation!(MemoryElements, 5);  // (addr_space, addr, clk, value, is_write)
relation!(DisplayElements, 5); // (clk, x, y, prev_value, new_value)

/// Macro to add a LogUp relation entry in an evaluator.
/// Usage: add_to_relation!(eval, relation, multiplicity, col1, col2, ...);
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
/// These contain the actual relation types for LogUp verification.
#[derive(Clone, Debug)]
pub struct LookupElements {
    /// Elements for memory relation: (addr_space, addr, clk, value, is_write)
    pub memory: [QM31; 5],
    /// Elements for display relation: (clk, x, y, prev_value, new_value)
    pub display: [QM31; 5],
    /// Memory relation for LogUp (FrameworkEval compatible)
    pub memory_relation: MemoryElements,
    /// Display relation for LogUp (FrameworkEval compatible)
    pub display_relation: DisplayElements,
}

impl Default for LookupElements {
    fn default() -> Self {
        Self {
            memory: [QM31::from_u32_unchecked(0, 0, 0, 0); 5],
            display: [QM31::from_u32_unchecked(0, 0, 0, 0); 5],
            memory_relation: MemoryElements::dummy(),
            display_relation: DisplayElements::dummy(),
        }
    }
}

impl LookupElements {
    /// Create lookup elements from raw values (for testing or deterministic replay).
    pub fn from_raw(memory: [QM31; 5], display: [QM31; 5]) -> Self {
        Self {
            memory,
            display,
            memory_relation: MemoryElements::dummy(),
            display_relation: DisplayElements::dummy(),
        }
    }

    /// Draw lookup elements from a channel.
    pub fn draw(channel: &mut impl stwo::core::channel::Channel) -> Self {
        // Draw raw elements for interaction trace generation
        // Uses the old formula: elements[0] + elements[1]*v0 + elements[2]*v1 + ...
        let mut memory = [QM31::from_u32_unchecked(0, 0, 0, 0); 5];
        let mut display = [QM31::from_u32_unchecked(0, 0, 0, 0); 5];

        for i in 0..5 {
            memory[i] = channel.draw_secure_felt();
        }
        for i in 0..5 {
            display[i] = channel.draw_secure_felt();
        }

        // Also draw relations for FrameworkEval (uses different formula)
        let memory_relation = MemoryElements::draw(channel);
        let display_relation = DisplayElements::draw(channel);

        Self {
            memory,
            display,
            memory_relation,
            display_relation,
        }
    }
}

/// Memory relation: connects CPU memory ops to memory trace.
///
/// Tuple: (addr_space, addr, clk, value, is_write)
pub struct MemoryRelation;

impl MemoryRelation {
    /// Compute the denominator for a memory access in LogUp.
    pub fn compute_denom(
        elements: &[QM31; 5],
        addr_space: M31,
        addr: M31,
        clk: M31,
        value: M31,
        is_write: M31,
    ) -> QM31 {
        let mut denom = elements[0];
        denom += QM31::from(addr_space);
        denom += elements[1] * QM31::from(addr);
        denom += elements[2] * QM31::from(clk);
        denom += elements[3] * QM31::from(value);
        denom += elements[4] * QM31::from(is_write);
        denom
    }
}

/// Display relation: connects CPU pixel ops to display trace.
///
/// Tuple: (clk, x, y, prev_value, new_value)
pub struct DisplayRelation;

impl DisplayRelation {
    /// Compute the denominator for a display access in LogUp.
    pub fn compute_denom(
        elements: &[QM31; 5],
        clk: M31,
        x: M31,
        y: M31,
        prev_value: M31,
        new_value: M31,
    ) -> QM31 {
        let mut denom = elements[0];
        denom += QM31::from(clk);
        denom += elements[1] * QM31::from(x);
        denom += elements[2] * QM31::from(y);
        denom += elements[3] * QM31::from(prev_value);
        denom += elements[4] * QM31::from(new_value);
        denom
    }
}
