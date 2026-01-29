//! LogUp relation definitions for memory and display consistency.
//!
//! These relations connect the CPU trace to memory and display traces
//! via permutation arguments (LogUp protocol).

use stwo::core::fields::m31::M31;
use stwo::core::fields::qm31::QM31;
use stwo_constraint_framework::relation;

// Generate memory relation type using STWO's macro.
// Memory relation tuple: (addr_space, addr, clk, value, is_write)
relation!(MemoryElements, 5);

// Generate display relation type using STWO's macro.
// Display relation tuple: (clk, x, y, prev_value, new_value)
relation!(DisplayElements, 5);

/// Lookup elements drawn from the channel after commitment.
/// These random values combine relation tuples into single field elements.
#[derive(Clone, Debug)]
pub struct LookupElements {
    /// Elements for memory relation: (addr_space, addr, clk, value, is_write)
    pub memory: [QM31; 5],
    /// Elements for display relation: (clk, x, y, prev_value, new_value)
    pub display: [QM31; 5],
}

impl Default for LookupElements {
    fn default() -> Self {
        Self {
            memory: [QM31::from_u32_unchecked(0, 0, 0, 0); 5],
            display: [QM31::from_u32_unchecked(0, 0, 0, 0); 5],
        }
    }
}

impl LookupElements {
    /// Create lookup elements from raw values (for testing or deterministic replay).
    pub fn from_raw(memory: [QM31; 5], display: [QM31; 5]) -> Self {
        Self { memory, display }
    }

    /// Convert to MemoryElements for use with FrameworkEval.
    /// Note: Currently uses dummy elements. For production, use draw_from_channel.
    pub fn to_memory_elements(&self) -> MemoryElements {
        // For now use dummy - full integration would draw from channel
        MemoryElements::dummy()
    }

    /// Convert to DisplayElements for use with FrameworkEval.
    /// Note: Currently uses dummy elements. For production, use draw_from_channel.
    pub fn to_display_elements(&self) -> DisplayElements {
        // For now use dummy - full integration would draw from channel
        DisplayElements::dummy()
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
