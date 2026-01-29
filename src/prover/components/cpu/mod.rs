//! CPU component: instruction execution constraints.
//!
//! This component verifies that each instruction execution is valid:
//! - Instruction decode matches opcode
//! - State transitions are correct for each instruction type
//! - Memory accesses are recorded correctly (via LogUp)

use stwo::core::air::accumulation::PointEvaluationAccumulator;
use stwo::core::air::Component;
use stwo::core::circle::CirclePoint;
use stwo::core::fields::qm31::SecureField;
use stwo::core::pcs::TreeVec;
use stwo::core::ColumnVec;
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::{ComponentProver, DomainEvaluationAccumulator, Trace};

use crate::prover::relations::LookupElements;

/// Number of trace columns the CPU component reads.
pub const NUM_CPU_COLUMNS: usize = 72;

/// Log2 of the constraint degree bound.
const LOG_CONSTRAINT_DEGREE: u32 = 1;

/// CPU component that implements Component and ComponentProver directly.
///
/// This gives us precise control over the trace structure to match
/// what's committed in the prover.
pub struct CpuComponent {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
}

impl CpuComponent {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self { log_size, lookup_elements }
    }
}

impl Component for CpuComponent {
    fn n_constraints(&self) -> usize {
        // No constraints for bootstrap version
        0
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + LOG_CONSTRAINT_DEGREE
    }

    fn trace_log_degree_bounds(&self) -> TreeVec<ColumnVec<u32>> {
        // We have one tree (tree 0) with NUM_CPU_COLUMNS columns,
        // all of the same log_size.
        TreeVec::new(vec![vec![self.log_size; NUM_CPU_COLUMNS]])
    }

    fn mask_points(
        &self,
        point: CirclePoint<SecureField>,
    ) -> TreeVec<ColumnVec<Vec<CirclePoint<SecureField>>>> {
        // For each column, we read at offset 0 (current row only).
        // This creates one mask point per column.
        let points_per_column = vec![vec![point]; NUM_CPU_COLUMNS];
        TreeVec::new(vec![points_per_column])
    }

    fn preprocessed_column_indices(&self) -> ColumnVec<usize> {
        // No preprocessed columns
        vec![]
    }

    fn evaluate_constraint_quotients_at_point(
        &self,
        _point: CirclePoint<SecureField>,
        _mask: &TreeVec<ColumnVec<Vec<SecureField>>>,
        _evaluation_accumulator: &mut PointEvaluationAccumulator,
    ) {
        // No constraints to evaluate for bootstrap version
    }
}

impl ComponentProver<SimdBackend> for CpuComponent {
    fn evaluate_constraint_quotients_on_domain(
        &self,
        _trace: &Trace<'_, SimdBackend>,
        _evaluation_accumulator: &mut DomainEvaluationAccumulator<SimdBackend>,
    ) {
        // No constraints to evaluate for bootstrap version.
        // This allows the prover to generate a valid (trivial) proof.
    }
}

/// Legacy wrapper for backward compatibility.
pub struct CpuConstraints {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
}

impl CpuConstraints {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self { log_size, lookup_elements }
    }

    pub fn n_constraints(&self) -> usize {
        0
    }

    pub fn max_constraint_degree(&self) -> u32 {
        self.log_size + LOG_CONSTRAINT_DEGREE
    }
}
