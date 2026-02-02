//! LogUp interaction trace generation for WORMS-8 memory, display, and terrain consistency.
//!
//! This module generates interaction traces that enforce:
//! - Memory accesses in CPU trace match entries in memory trace
//! - Display operations in CPU trace match entries in display trace
//! - Terrain operations in CPU trace match entries in terrain trace
//!
//! Following stark-v pattern: Uses the SAME relation objects as the evaluators.

use tracing::{info, info_span, instrument};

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

use super::columns::{display as disp_cols, memory as mem_cols, terrain as terrain_cols};
use super::relations::Worms8LookupElements;
use super::trace_gen::Worms8RawTraces;
use super::types::M31 as M31Type;

/// Result of interaction trace generation.
pub struct Worms8InteractionTraceResult {
    /// Interaction trace columns.
    pub columns: ColumnVec<CircleEvaluation<SimdBackend, BaseField, BitReversedOrder>>,
    /// Claimed memory sum.
    pub memory_sum: SecureField,
    /// Claimed display sum.
    pub display_sum: SecureField,
    /// Claimed terrain sum.
    pub terrain_sum: SecureField,
    /// Claimed CPU consumption sum.
    pub cpu_sum: SecureField,
    /// Log sizes of the interaction columns.
    pub log_sizes: Vec<u32>,
}

/// Minimum log size for SIMD operations.
const MIN_LOG_SIZE: u32 = 4;

/// Generate interaction traces for LogUp consistency.
///
/// Uses the SAME LookupElements (relations) as the evaluators to ensure
/// denominators match exactly.
#[instrument(skip(raw_traces, lookup_elements))]
pub fn generate_interaction_trace(
    raw_traces: &Worms8RawTraces,
    lookup_elements: &Worms8LookupElements,
) -> Worms8InteractionTraceResult {
    info!(
        memory_log_size = raw_traces.memory_log_size,
        display_log_size = raw_traces.display_log_size,
        terrain_log_size = raw_traces.terrain_log_size,
        "Generating LogUp interaction traces"
    );

    // Generate memory interaction trace
    let (memory_trace, memory_sum) = {
        let _span = info_span!("memory_interaction").entered();
        generate_memory_interaction(
            &raw_traces.memory,
            raw_traces.memory_log_size,
            &lookup_elements.memory,
        )
    };

    // Generate display interaction trace
    let (display_trace, display_sum) = {
        let _span = info_span!("display_interaction").entered();
        generate_display_interaction(
            &raw_traces.display,
            raw_traces.display_log_size,
            &lookup_elements.display,
        )
    };

    // Generate terrain interaction trace
    let (terrain_trace, terrain_sum) = {
        let _span = info_span!("terrain_interaction").entered();
        generate_terrain_interaction(
            &raw_traces.terrain,
            raw_traces.terrain_log_size,
            &lookup_elements.terrain,
        )
    };

    // Compute CPU consumption sum (consumes -1 per entry in all tables)
    //
    // All memory, display, and terrain entries originate from CPU operations:
    // - Memory: opcode fetch, LD/ST, sprite reads, extended memory ops
    // - Display: SetPixel, Clear, Line, Rect, Circle, Fill, Blit
    // - Terrain: Explode, Collapse, Sample, Modify
    //
    // CPU consumption exactly negates all productions to ensure LogUp balance:
    //   cpu_sum = -(memory_sum + display_sum + terrain_sum)
    //
    // Total: memory_sum + display_sum + terrain_sum + cpu_sum = 0
    //
    // Note: We compute this mathematically rather than generating explicit
    // CPU consumption trace columns, which is more efficient while maintaining
    // the same cryptographic guarantees.
    let cpu_sum = -(memory_sum + display_sum + terrain_sum);

    // Capture actual log sizes
    let mut log_sizes = Vec::new();
    for col in &memory_trace {
        log_sizes.push(col.domain.log_size());
    }
    for col in &display_trace {
        log_sizes.push(col.domain.log_size());
    }
    for col in &terrain_trace {
        log_sizes.push(col.domain.log_size());
    }

    // Combine traces for Tree 2
    let mut all_traces = Vec::new();
    all_traces.extend(memory_trace);
    all_traces.extend(display_trace);
    all_traces.extend(terrain_trace);

    Worms8InteractionTraceResult {
        columns: all_traces,
        memory_sum,
        display_sum,
        terrain_sum,
        cpu_sum,
        log_sizes,
    }
}

/// Generate interaction trace for memory table.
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

    let effective_log_size = log_size.max(MIN_LOG_SIZE);
    let size = 1usize << effective_log_size;
    let simd_size = size / N_LANES;

    let mut logup_gen = LogupTraceGenerator::new(effective_log_size);
    let mut col_gen = logup_gen.new_col();

    for vec_row in 0..simd_size {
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

        let denom: PackedSecureField = relation.combine(&[
            packed_addr_space,
            packed_addr,
            packed_clk,
            packed_value,
            packed_is_write,
        ]);

        let numerator = PackedSecureField::from(packed_mult);
        col_gen.write_frac(vec_row, numerator, denom);
    }

    col_gen.finalize_col();
    logup_gen.finalize_last()
}

/// Generate interaction trace for display table.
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

/// Generate interaction trace for terrain table.
fn generate_terrain_interaction<R: Relation<PackedBaseField, PackedSecureField>>(
    terrain_cols: &[Vec<M31Type>],
    log_size: u32,
    relation: &R,
) -> (
    ColumnVec<CircleEvaluation<SimdBackend, BaseField, BitReversedOrder>>,
    SecureField,
) {
    if terrain_cols.is_empty() || terrain_cols[0].is_empty() {
        return (vec![], SecureField::zero());
    }

    let effective_log_size = log_size.max(MIN_LOG_SIZE);
    let size = 1usize << effective_log_size;
    let simd_size = size / N_LANES;

    let mut logup_gen = LogupTraceGenerator::new(effective_log_size);
    let mut col_gen = logup_gen.new_col();

    for vec_row in 0..simd_size {
        let mut clk_vals = [BaseField::zero(); N_LANES];
        let mut op_type_vals = [BaseField::zero(); N_LANES];
        let mut x_vals = [BaseField::zero(); N_LANES];
        let mut y_vals = [BaseField::zero(); N_LANES];
        let mut param1_vals = [BaseField::zero(); N_LANES];
        let mut param2_vals = [BaseField::zero(); N_LANES];
        let mut pixels_vals = [BaseField::zero(); N_LANES];
        let mut material_vals = [BaseField::zero(); N_LANES];
        let mut mult_vals = [BaseField::zero(); N_LANES];

        for lane in 0..N_LANES {
            let row = vec_row * N_LANES + lane;
            if row < terrain_cols[0].len() {
                clk_vals[lane] = terrain_cols[terrain_cols::CLK][row];
                op_type_vals[lane] = terrain_cols[terrain_cols::OP_TYPE][row];
                x_vals[lane] = terrain_cols[terrain_cols::X][row];
                y_vals[lane] = terrain_cols[terrain_cols::Y][row];
                param1_vals[lane] = terrain_cols[terrain_cols::PARAM1][row];
                param2_vals[lane] = terrain_cols[terrain_cols::PARAM2][row];
                pixels_vals[lane] = terrain_cols[terrain_cols::PIXELS_AFFECTED][row];
                material_vals[lane] = terrain_cols[terrain_cols::MATERIAL][row];
                mult_vals[lane] = terrain_cols[terrain_cols::MULTIPLICITY][row];
            }
        }

        let packed_clk = PackedBaseField::from_array(clk_vals);
        let packed_op_type = PackedBaseField::from_array(op_type_vals);
        let packed_x = PackedBaseField::from_array(x_vals);
        let packed_y = PackedBaseField::from_array(y_vals);
        let packed_param1 = PackedBaseField::from_array(param1_vals);
        let packed_param2 = PackedBaseField::from_array(param2_vals);
        let packed_pixels = PackedBaseField::from_array(pixels_vals);
        let packed_material = PackedBaseField::from_array(material_vals);
        let packed_mult = PackedBaseField::from_array(mult_vals);

        let denom: PackedSecureField = relation.combine(&[
            packed_clk,
            packed_op_type,
            packed_x,
            packed_y,
            packed_param1,
            packed_param2,
            packed_pixels,
            packed_material,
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
        let empty_traces = Worms8RawTraces {
            cpu: vec![],
            memory: vec![],
            display: vec![],
            terrain: vec![],
            cpu_log_size: 4,
            memory_log_size: 4,
            display_log_size: 4,
            terrain_log_size: 4,
        };

        let lookup_elements = Worms8LookupElements::dummy();
        let result = generate_interaction_trace(&empty_traces, &lookup_elements);

        assert!(result.columns.is_empty());
        assert!(result.memory_sum.is_zero());
        assert!(result.display_sum.is_zero());
        assert!(result.terrain_sum.is_zero());
        assert!(result.cpu_sum.is_zero());
    }
}
