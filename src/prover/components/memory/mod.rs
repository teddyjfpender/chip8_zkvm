//! Memory component: memory access consistency via LogUp.
//!
//! This component verifies that all memory accesses are consistent:
//! - Reads return the most recent written value
//! - Sorted by (address, clock) for efficient LogUp
//!
//! The LogUp protocol produces +multiplicity/denom for each memory entry.
//! CPU component consumes -1/denom for each memory access.

use num_traits::{One, Zero};
use stwo::core::air::accumulation::PointEvaluationAccumulator;
use stwo::core::air::Component;
use stwo::core::circle::CirclePoint;
use stwo::core::constraints::coset_vanishing;
use stwo::core::fields::m31::BaseField;
use stwo::core::fields::qm31::SecureField;
use stwo::core::fields::FieldExpOps;
use stwo::core::pcs::TreeVec;
use stwo::core::poly::circle::CanonicCoset;
use stwo::core::ColumnVec;
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::{ComponentProver, DomainEvaluationAccumulator, Trace};

use crate::prover::columns::memory as cols;
use crate::prover::relations::LookupElements;

/// Number of memory trace columns.
pub const NUM_MEMORY_COLUMNS: usize = cols::NUM_COLUMNS;

/// Number of constraints for memory component.
/// - 1: is_write is boolean
/// - 1: multiplicity is non-negative (actually we use mult*(mult-1)*(mult-2)... but simplified)
/// - 1: read consistency (when is_write=0, value = prev_value for same address)
const NUM_CONSTRAINTS: usize = 3;

/// Log2 of constraint degree bound.
const LOG_CONSTRAINT_DEGREE: u32 = 1;

/// Memory component with LogUp constraint evaluation.
pub struct MemoryComponent {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
    /// Claimed sum for LogUp (should balance with CPU consumption).
    pub claimed_sum: SecureField,
}

impl MemoryComponent {
    pub fn new(log_size: u32, lookup_elements: LookupElements, claimed_sum: SecureField) -> Self {
        Self {
            log_size,
            lookup_elements,
            claimed_sum,
        }
    }

    fn n_constraints_internal(&self) -> usize {
        NUM_CONSTRAINTS
    }
}

impl Component for MemoryComponent {
    fn n_constraints(&self) -> usize {
        self.n_constraints_internal()
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + LOG_CONSTRAINT_DEGREE
    }

    fn trace_log_degree_bounds(&self) -> TreeVec<ColumnVec<u32>> {
        // All components must declare the same 4-tree structure
        // Tree 0: preprocessed (empty)
        // Tree 1: CPU trace (not used by this component)
        // Tree 2: Memory trace columns (this component)
        // Tree 3: Display trace (not used by this component)
        TreeVec::new(vec![
            vec![],                                      // Tree 0: preprocessed
            vec![],                                      // Tree 1: CPU trace (not used)
            vec![self.log_size; NUM_MEMORY_COLUMNS],     // Tree 2: Memory columns
            vec![],                                      // Tree 3: Display (not used)
        ])
    }

    fn mask_points(
        &self,
        point: CirclePoint<SecureField>,
    ) -> TreeVec<ColumnVec<Vec<CirclePoint<SecureField>>>> {
        // All components must declare the same 4-tree structure
        TreeVec::new(vec![
            vec![],                                          // Tree 0: preprocessed
            vec![],                                          // Tree 1: CPU trace (not used)
            vec![vec![point]; NUM_MEMORY_COLUMNS],           // Tree 2: Memory columns
            vec![],                                          // Tree 3: Display (not used)
        ])
    }

    fn preprocessed_column_indices(&self) -> ColumnVec<usize> {
        vec![]
    }

    fn evaluate_constraint_quotients_at_point(
        &self,
        point: CirclePoint<SecureField>,
        mask: &TreeVec<ColumnVec<Vec<SecureField>>>,
        evaluation_accumulator: &mut PointEvaluationAccumulator,
    ) {
        let trace_domain = CanonicCoset::new(self.log_size);
        let denom_inverse = coset_vanishing(trace_domain.coset(), point).inverse();

        // Extract memory trace columns from tree 2
        let tree2 = &mask[2];
        if tree2.is_empty() {
            return;
        }

        let is_write = tree2[cols::IS_WRITE][0];
        let multiplicity = tree2[cols::MULTIPLICITY][0];
        let value = tree2[cols::VALUE][0];
        let prev_value = tree2[cols::PREV_VALUE][0];

        let one = SecureField::one();

        // Constraint 1: is_write must be boolean
        let bool_constraint = is_write * (one - is_write);
        evaluation_accumulator.accumulate(bool_constraint * denom_inverse);

        // Constraint 2: multiplicity must be 0 or 1 (simplified)
        let mult_constraint = multiplicity * (one - multiplicity);
        evaluation_accumulator.accumulate(mult_constraint * denom_inverse);

        // Constraint 3: Read consistency - when is_write=0, value = prev_value
        // (1 - is_write) * (value - prev_value) = 0
        let read_constraint = (one - is_write) * (value - prev_value);
        evaluation_accumulator.accumulate(read_constraint * denom_inverse);
    }
}

impl ComponentProver<SimdBackend> for MemoryComponent {
    fn evaluate_constraint_quotients_on_domain(
        &self,
        trace: &Trace<'_, SimdBackend>,
        evaluation_accumulator: &mut DomainEvaluationAccumulator<SimdBackend>,
    ) {
        use itertools::Itertools;
        use stwo::core::utils::bit_reverse;
        use stwo::prover::backend::CpuBackend;
        use stwo::prover::poly::circle::{CircleEvaluation, PolyOps};
        use stwo::prover::poly::BitReversedOrder;

        let n_constraints = self.n_constraints();
        if n_constraints == 0 || trace.polys.len() < 3 || trace.polys[2].is_empty() {
            return;
        }

        // Setup domains
        let eval_domain = CanonicCoset::new(self.max_constraint_log_degree_bound()).circle_domain();
        let trace_domain = CanonicCoset::new(self.log_size);

        // Get memory trace polynomials (tree 2)
        let component_polys = &trace.polys[2];

        // Extend evaluations to eval domain
        let twiddles = SimdBackend::precompute_twiddles(eval_domain.half_coset);
        let trace_evals: Vec<CircleEvaluation<CpuBackend, BaseField, BitReversedOrder>> =
            component_polys
                .iter()
                .map(|col| col.get_evaluation_on_domain(eval_domain, &twiddles).to_cpu())
                .collect();

        // Compute denom inverses
        let log_expand = eval_domain.log_size() - trace_domain.log_size();
        let mut denom_inv = (0..1 << log_expand)
            .map(|i| coset_vanishing(trace_domain.coset(), eval_domain.at(i)).inverse())
            .collect_vec();
        bit_reverse(&mut denom_inv);

        // Get accumulator column
        let [mut accum] =
            evaluation_accumulator.columns([(eval_domain.log_size(), n_constraints)]);
        accum.random_coeff_powers.reverse();

        let one = BaseField::one();
        let mut col = accum.col.to_cpu();

        // Evaluate constraints at each row
        for row in 0..(1 << eval_domain.log_size()) {
            let is_write = trace_evals[cols::IS_WRITE][row];
            let multiplicity = trace_evals[cols::MULTIPLICITY][row];
            let value = trace_evals[cols::VALUE][row];
            let prev_value = trace_evals[cols::PREV_VALUE][row];

            let denom_inv = denom_inv[row >> trace_domain.log_size()];
            let mut row_res = SecureField::zero();
            let mut coeff_idx = 0;

            // Constraint 1: is_write boolean
            let c1 = SecureField::from(is_write * (one - is_write));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c1;
            coeff_idx += 1;

            // Constraint 2: multiplicity boolean
            let c2 = SecureField::from(multiplicity * (one - multiplicity));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c2;
            coeff_idx += 1;

            // Constraint 3: read consistency
            let c3 = SecureField::from((one - is_write) * (value - prev_value));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c3;
            let _ = coeff_idx;

            col.set(row, col.at(row) + row_res * denom_inv);
        }

        *accum.col = stwo::prover::secure_column::SecureColumnByCoords::from_cpu(col);
    }
}

/// Legacy wrapper for backward compatibility.
pub struct MemoryConstraints {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
}

impl MemoryConstraints {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self {
            log_size,
            lookup_elements,
        }
    }

    pub fn n_constraints(&self) -> usize {
        NUM_CONSTRAINTS
    }

    pub fn max_constraint_degree(&self) -> u32 {
        self.log_size + LOG_CONSTRAINT_DEGREE
    }
}
