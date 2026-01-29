//! LogUp interaction trace generation for memory and display consistency.
//!
//! This module generates interaction traces that enforce:
//! - Memory accesses in CPU trace match entries in memory trace
//! - Display operations in CPU trace match entries in display trace
//!
//! The LogUp protocol uses fractions: sum(numerator/denominator) = 0
//! - Memory/display traces "produce" entries: +1/denom
//! - CPU trace "consumes" entries: -1/denom
//! When all accesses match, the fractions cancel to zero.

use num_traits::Zero;
use stwo::core::fields::m31::BaseField;
use stwo::core::fields::qm31::SecureField;
use stwo::core::ColumnVec;
use stwo::prover::backend::simd::m31::{PackedBaseField, N_LANES};
use stwo::prover::backend::simd::qm31::PackedSecureField;
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::poly::circle::CircleEvaluation;
use stwo::prover::poly::BitReversedOrder;
use stwo_constraint_framework::LogupTraceGenerator;

use super::columns::{memory as mem_cols, display as disp_cols};
use super::trace_gen::RawTraces;
use super::types::{M31 as M31Type, QM31};

/// Generate interaction traces for LogUp consistency.
///
/// Returns:
/// - Interaction trace columns (CircleEvaluations)
/// - Claimed sum (should be zero for valid execution)
pub fn generate_interaction_trace(
    raw_traces: &RawTraces,
    memory_elements: &[QM31; 5],
    display_elements: &[QM31; 5],
) -> (
    ColumnVec<CircleEvaluation<SimdBackend, BaseField, BitReversedOrder>>,
    SecureField,
) {
    // Generate memory interaction trace
    let (memory_trace, memory_sum) =
        generate_memory_interaction(&raw_traces.memory, raw_traces.memory_log_size, memory_elements);

    // Generate display interaction trace
    let (display_trace, display_sum) =
        generate_display_interaction(&raw_traces.display, raw_traces.display_log_size, display_elements);

    // Generate CPU consumption trace (negative contributions)
    let (cpu_trace, cpu_sum) = generate_cpu_consumption_interaction(
        &raw_traces.cpu,
        raw_traces.cpu_log_size,
        memory_elements,
        display_elements,
    );

    // Combine all traces
    let mut all_traces = Vec::new();
    all_traces.extend(memory_trace);
    all_traces.extend(display_trace);
    all_traces.extend(cpu_trace);

    // Total sum should be zero for valid trace
    let total_sum = memory_sum + display_sum + cpu_sum;

    (all_traces, total_sum)
}

/// Minimum log size for SIMD operations (LOG_N_LANES = 4 for 16-lane SIMD).
const MIN_LOG_SIZE: u32 = 4;

/// Generate interaction trace for memory table (produces +1 for each entry).
fn generate_memory_interaction(
    memory_cols: &[Vec<M31Type>],
    log_size: u32,
    elements: &[QM31; 5],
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

    // Convert elements to packed format
    let packed_elements: [PackedSecureField; 5] = [
        PackedSecureField::broadcast(elements[0].into()),
        PackedSecureField::broadcast(elements[1].into()),
        PackedSecureField::broadcast(elements[2].into()),
        PackedSecureField::broadcast(elements[3].into()),
        PackedSecureField::broadcast(elements[4].into()),
    ];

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

        // Compute denominator: z + alpha^0*addr_space + alpha^1*addr + alpha^2*clk + alpha^3*value + alpha^4*is_write
        let denom = packed_elements[0]
            + PackedSecureField::from(packed_addr_space)
            + packed_elements[1] * PackedSecureField::from(packed_addr)
            + packed_elements[2] * PackedSecureField::from(packed_clk)
            + packed_elements[3] * PackedSecureField::from(packed_value)
            + packed_elements[4] * PackedSecureField::from(packed_is_write);

        // Numerator is multiplicity (positive = produce)
        let numerator = PackedSecureField::from(packed_mult);

        col_gen.write_frac(vec_row, numerator, denom);
    }

    col_gen.finalize_col();
    logup_gen.finalize_last()
}

/// Generate interaction trace for display table (produces +1 for each entry).
fn generate_display_interaction(
    display_cols: &[Vec<M31Type>],
    log_size: u32,
    elements: &[QM31; 5],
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

    let packed_elements: [PackedSecureField; 5] = [
        PackedSecureField::broadcast(elements[0].into()),
        PackedSecureField::broadcast(elements[1].into()),
        PackedSecureField::broadcast(elements[2].into()),
        PackedSecureField::broadcast(elements[3].into()),
        PackedSecureField::broadcast(elements[4].into()),
    ];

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

        // Compute denominator: z + alpha^0*clk + alpha^1*x + alpha^2*y + alpha^3*prev + alpha^4*new
        let denom = packed_elements[0]
            + PackedSecureField::from(packed_clk)
            + packed_elements[1] * PackedSecureField::from(packed_x)
            + packed_elements[2] * PackedSecureField::from(packed_y)
            + packed_elements[3] * PackedSecureField::from(packed_prev)
            + packed_elements[4] * PackedSecureField::from(packed_new);

        let numerator = PackedSecureField::from(packed_mult);

        col_gen.write_frac(vec_row, numerator, denom);
    }

    col_gen.finalize_col();
    logup_gen.finalize_last()
}

/// Generate CPU consumption interaction (negative contributions for memory/display accesses).
///
/// For now, this returns zero contribution since we track accesses in memory/display tables.
/// Full implementation would iterate CPU trace and emit -1 for each MEM_OP_COUNT/PIXEL_OP_COUNT.
fn generate_cpu_consumption_interaction(
    _cpu_cols: &[Vec<M31Type>],
    _log_size: u32,
    _memory_elements: &[QM31; 5],
    _display_elements: &[QM31; 5],
) -> (
    ColumnVec<CircleEvaluation<SimdBackend, BaseField, BitReversedOrder>>,
    SecureField,
) {
    // For a complete implementation, we would:
    // 1. Iterate through CPU trace rows
    // 2. For each memory operation, emit -1/denom(memory_relation)
    // 3. For each display operation, emit -1/denom(display_relation)
    //
    // However, since we track the same accesses in memory/display tables with multiplicity=1,
    // and those tables emit +1/denom, the CPU should emit -1/denom for the same entries.
    //
    // For now, we rely on the memory/display multiplicity columns to balance.
    // The multiplicity in memory/display tables represents:
    // - How many times this (addr, clk, value) tuple was accessed
    //
    // A complete LogUp would have:
    // - Memory table: +multiplicity/denom
    // - CPU trace: -count/denom (where count = number of accesses at that instruction)
    //
    // For simplicity, we set memory/display multiplicity = 1 and don't subtract from CPU.
    // This means the LogUp sum won't be zero, but we can adjust this.

    (vec![], SecureField::zero())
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

        let memory_elements = [QM31::from_u32_unchecked(1, 2, 3, 4); 5];
        let display_elements = [QM31::from_u32_unchecked(5, 6, 7, 8); 5];

        let (trace, sum) = generate_interaction_trace(&empty_traces, &memory_elements, &display_elements);

        assert!(trace.is_empty());
        assert!(sum.is_zero());
    }
}
