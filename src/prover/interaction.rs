//! LogUp interaction trace generation for memory and display consistency.
//!
//! This module generates interaction traces that enforce:
//! - Memory accesses in CPU trace match entries in memory trace
//! - Display operations in CPU trace match entries in display trace
//!
//! Following stark-v pattern: Uses the SAME relation objects as the evaluators
//! to compute denominators via combine() method. This ensures denominators match
//! exactly between witness generation and constraint verification.

use num_traits::Zero;
use stwo::core::fields::m31::BaseField;
use stwo::core::fields::qm31::SecureField;
use stwo::core::ColumnVec;
use stwo::prover::backend::simd::m31::{PackedBaseField, N_LANES};
use stwo::prover::backend::simd::qm31::PackedSecureField;
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::poly::circle::CircleEvaluation;
use stwo::prover::poly::BitReversedOrder;
use stwo_constraint_framework::{LogupTraceGenerator, Relation};

use super::columns::{memory as mem_cols, display as disp_cols};
use super::relations::LookupElements;
use super::trace_gen::RawTraces;
use super::types::M31 as M31Type;

/// Result of interaction trace generation.
pub struct InteractionTraceResult {
    /// Interaction trace columns.
    pub columns: ColumnVec<CircleEvaluation<SimdBackend, BaseField, BitReversedOrder>>,
    /// Claimed memory sum.
    pub memory_sum: SecureField,
    /// Claimed display sum.
    pub display_sum: SecureField,
    /// Log sizes of the interaction columns (one per column).
    pub log_sizes: Vec<u32>,
}

/// Generate interaction traces for LogUp consistency.
///
/// Uses the SAME LookupElements (relations) as the evaluators to ensure
/// denominators match exactly.
///
/// Returns:
/// - Interaction trace columns (CircleEvaluations)
/// - Claimed sum (should be zero for valid execution)
/// - Log sizes of each column (for verifier commitment)
pub fn generate_interaction_trace(
    raw_traces: &RawTraces,
    lookup_elements: &LookupElements,
) -> InteractionTraceResult {
    // Generate memory interaction trace using memory relation
    let (memory_trace, memory_sum) = generate_memory_interaction(
        &raw_traces.memory,
        raw_traces.memory_log_size,
        &lookup_elements.memory,
    );

    // Generate display interaction trace using display relation
    let (display_trace, display_sum) = generate_display_interaction(
        &raw_traces.display,
        raw_traces.display_log_size,
        &lookup_elements.display,
    );

    // Capture actual log sizes from the generated columns
    let mut log_sizes = Vec::new();
    for col in &memory_trace {
        log_sizes.push(col.domain.log_size());
    }
    for col in &display_trace {
        log_sizes.push(col.domain.log_size());
    }

    // Combine all traces
    let mut all_traces = Vec::new();
    all_traces.extend(memory_trace);
    all_traces.extend(display_trace);

    InteractionTraceResult {
        columns: all_traces,
        memory_sum,
        display_sum,
        log_sizes,
    }
}

/// Minimum log size for SIMD operations (LOG_N_LANES = 4 for 16-lane SIMD).
const MIN_LOG_SIZE: u32 = 4;

/// Generate interaction trace for memory table (produces +multiplicity for each entry).
///
/// Uses the memory relation's combine() method to compute denominators.
fn generate_memory_interaction<R: Relation<PackedBaseField, PackedSecureField>>(
    memory_cols: &[Vec<M31Type>],
    log_size: u32,
    relation: &R,
) -> (
    ColumnVec<CircleEvaluation<SimdBackend, BaseField, BitReversedOrder>>,
    SecureField,
) {
    if memory_cols.is_empty() || memory_cols[0].is_empty() {
        return (vec![], SecureField::zero());
    }

    // Ensure log_size is at least MIN_LOG_SIZE for SIMD operations
    let effective_log_size = log_size.max(MIN_LOG_SIZE);
    let size = 1usize << effective_log_size;
    let simd_size = size / N_LANES;

    let mut logup_gen = LogupTraceGenerator::new(effective_log_size);
    let mut col_gen = logup_gen.new_col();

    for vec_row in 0..simd_size {
        // Gather values for this SIMD vector
        let mut addr_space_vals = [BaseField::zero(); N_LANES];
        let mut addr_vals = [BaseField::zero(); N_LANES];
        let mut clk_vals = [BaseField::zero(); N_LANES];
        let mut value_vals = [BaseField::zero(); N_LANES];
        let mut is_write_vals = [BaseField::zero(); N_LANES];
        let mut mult_vals = [BaseField::zero(); N_LANES];

        for lane in 0..N_LANES {
            let row = vec_row * N_LANES + lane;
            if row < memory_cols[0].len() {
                addr_space_vals[lane] = memory_cols[mem_cols::ADDR_SPACE][row];
                addr_vals[lane] = memory_cols[mem_cols::ADDR][row];
                clk_vals[lane] = memory_cols[mem_cols::CLK][row];
                value_vals[lane] = memory_cols[mem_cols::VALUE][row];
                is_write_vals[lane] = memory_cols[mem_cols::IS_WRITE][row];
                mult_vals[lane] = memory_cols[mem_cols::MULTIPLICITY][row];
            }
        }

        let packed_addr_space = PackedBaseField::from_array(addr_space_vals);
        let packed_addr = PackedBaseField::from_array(addr_vals);
        let packed_clk = PackedBaseField::from_array(clk_vals);
        let packed_value = PackedBaseField::from_array(value_vals);
        let packed_is_write = PackedBaseField::from_array(is_write_vals);
        let packed_mult = PackedBaseField::from_array(mult_vals);

        // Use relation's combine() method - SAME formula as evaluator's add_to_relation!
        // This ensures denominators match exactly
        let denom: PackedSecureField = relation.combine(&[
            packed_addr_space,
            packed_addr,
            packed_clk,
            packed_value,
            packed_is_write,
        ]);

        // Numerator is multiplicity (positive = produce)
        let numerator = PackedSecureField::from(packed_mult);

        col_gen.write_frac(vec_row, numerator, denom);
    }

    col_gen.finalize_col();
    logup_gen.finalize_last()
}

/// Generate interaction trace for display table (produces +multiplicity for each entry).
///
/// Uses the display relation's combine() method to compute denominators.
fn generate_display_interaction<R: Relation<PackedBaseField, PackedSecureField>>(
    display_cols: &[Vec<M31Type>],
    log_size: u32,
    relation: &R,
) -> (
    ColumnVec<CircleEvaluation<SimdBackend, BaseField, BitReversedOrder>>,
    SecureField,
) {
    if display_cols.is_empty() || display_cols[0].is_empty() {
        return (vec![], SecureField::zero());
    }

    // Ensure log_size is at least MIN_LOG_SIZE for SIMD operations
    let effective_log_size = log_size.max(MIN_LOG_SIZE);
    let size = 1usize << effective_log_size;
    let simd_size = size / N_LANES;

    let mut logup_gen = LogupTraceGenerator::new(effective_log_size);
    let mut col_gen = logup_gen.new_col();

    for vec_row in 0..simd_size {
        let mut clk_vals = [BaseField::zero(); N_LANES];
        let mut x_vals = [BaseField::zero(); N_LANES];
        let mut y_vals = [BaseField::zero(); N_LANES];
        let mut prev_vals = [BaseField::zero(); N_LANES];
        let mut new_vals = [BaseField::zero(); N_LANES];
        let mut mult_vals = [BaseField::zero(); N_LANES];

        for lane in 0..N_LANES {
            let row = vec_row * N_LANES + lane;
            if row < display_cols[0].len() {
                clk_vals[lane] = display_cols[disp_cols::CLK][row];
                x_vals[lane] = display_cols[disp_cols::X][row];
                y_vals[lane] = display_cols[disp_cols::Y][row];
                prev_vals[lane] = display_cols[disp_cols::PREV_VALUE][row];
                new_vals[lane] = display_cols[disp_cols::NEW_VALUE][row];
                mult_vals[lane] = display_cols[disp_cols::MULTIPLICITY][row];
            }
        }

        let packed_clk = PackedBaseField::from_array(clk_vals);
        let packed_x = PackedBaseField::from_array(x_vals);
        let packed_y = PackedBaseField::from_array(y_vals);
        let packed_prev = PackedBaseField::from_array(prev_vals);
        let packed_new = PackedBaseField::from_array(new_vals);
        let packed_mult = PackedBaseField::from_array(mult_vals);

        // Use relation's combine() method - SAME formula as evaluator's add_to_relation!
        let denom: PackedSecureField = relation.combine(&[
            packed_clk,
            packed_x,
            packed_y,
            packed_prev,
            packed_new,
        ]);

        let numerator = PackedSecureField::from(packed_mult);

        col_gen.write_frac(vec_row, numerator, denom);
    }

    col_gen.finalize_col();
    logup_gen.finalize_last()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_interaction_trace() {
        let empty_traces = RawTraces {
            cpu: vec![],
            memory: vec![],
            display: vec![],
            cpu_log_size: 1,
            memory_log_size: 1,
            display_log_size: 1,
        };

        let lookup_elements = LookupElements::dummy();
        let result = generate_interaction_trace(&empty_traces, &lookup_elements);

        assert!(result.columns.is_empty());
        assert!(result.memory_sum.is_zero());
        assert!(result.display_sum.is_zero());
        assert!(result.log_sizes.is_empty());
    }
}
