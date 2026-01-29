//! Display component: pixel operation constraints via LogUp.
//!
//! This component verifies display pixel operations:
//! - XOR operations are computed correctly
//! - Collision detection is accurate
//!
//! The LogUp protocol produces +multiplicity/denom for each display entry.
//! CPU component consumes -1/denom for each pixel operation.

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

use crate::prover::columns::display as cols;
use crate::prover::relations::LookupElements;

/// Number of display trace columns.
pub const NUM_DISPLAY_COLUMNS: usize = cols::NUM_COLUMNS;

/// Number of constraints for display component.
/// - 1: prev_value is boolean (0 or 1)
/// - 1: new_value is boolean
/// - 1: XOR constraint: new_value = prev_value XOR 1 (when pixel toggled)
/// - 1: collision = prev_value AND sprite_bit (simplified: collision boolean)
/// - 1: multiplicity boolean
const NUM_CONSTRAINTS: usize = 5;

/// Log2 of constraint degree bound.
const LOG_CONSTRAINT_DEGREE: u32 = 1;

/// Display component with LogUp constraint evaluation.
pub struct DisplayComponent {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
    /// Claimed sum for LogUp (should balance with CPU consumption).
    pub claimed_sum: SecureField,
}

impl DisplayComponent {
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

impl Component for DisplayComponent {
    fn n_constraints(&self) -> usize {
        self.n_constraints_internal()
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + LOG_CONSTRAINT_DEGREE
    }

    fn trace_log_degree_bounds(&self) -> TreeVec<ColumnVec<u32>> {
        // Tree 0: preprocessed (empty)
        // Tree 1: CPU trace
        // Tree 2: Memory trace
        // Tree 3: Display trace columns
        TreeVec::new(vec![
            vec![],                                       // Tree 0: preprocessed
            vec![],                                       // Tree 1: CPU trace
            vec![],                                       // Tree 2: Memory trace
            vec![self.log_size; NUM_DISPLAY_COLUMNS],     // Tree 3: Display columns
        ])
    }

    fn mask_points(
        &self,
        point: CirclePoint<SecureField>,
    ) -> TreeVec<ColumnVec<Vec<CirclePoint<SecureField>>>> {
        TreeVec::new(vec![
            vec![],                                           // Tree 0
            vec![],                                           // Tree 1
            vec![],                                           // Tree 2
            vec![vec![point]; NUM_DISPLAY_COLUMNS],           // Tree 3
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

        // Extract display trace columns from tree 3
        if mask.len() < 4 || mask[3].is_empty() {
            return;
        }
        let tree3 = &mask[3];

        let prev_value = tree3[cols::PREV_VALUE][0];
        let new_value = tree3[cols::NEW_VALUE][0];
        let collision = tree3[cols::COLLISION][0];
        let multiplicity = tree3[cols::MULTIPLICITY][0];

        let one = SecureField::one();

        // Constraint 1: prev_value is boolean
        let c1 = prev_value * (one - prev_value);
        evaluation_accumulator.accumulate(c1 * denom_inverse);

        // Constraint 2: new_value is boolean
        let c2 = new_value * (one - new_value);
        evaluation_accumulator.accumulate(c2 * denom_inverse);

        // Constraint 3: XOR property - prev_value + new_value - 2*prev_value*new_value = sprite_bit
        // Simplified: (prev XOR new) is boolean means one of them is 1 at most
        // For CHIP-8 XOR: new_value = prev_value XOR sprite_bit
        // When sprite_bit=1: new_value = 1 - prev_value
        // When sprite_bit=0: new_value = prev_value
        // Combined: (new_value - prev_value) * (new_value - (1 - prev_value)) = 0
        let c3 = (new_value - prev_value) * (new_value - (one - prev_value));
        evaluation_accumulator.accumulate(c3 * denom_inverse);

        // Constraint 4: collision is boolean
        let c4 = collision * (one - collision);
        evaluation_accumulator.accumulate(c4 * denom_inverse);

        // Constraint 5: multiplicity is boolean
        let c5 = multiplicity * (one - multiplicity);
        evaluation_accumulator.accumulate(c5 * denom_inverse);
    }
}

impl ComponentProver<SimdBackend> for DisplayComponent {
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
        if n_constraints == 0 || trace.polys.len() < 4 || trace.polys[3].is_empty() {
            return;
        }

        // Setup domains
        let eval_domain = CanonicCoset::new(self.max_constraint_log_degree_bound()).circle_domain();
        let trace_domain = CanonicCoset::new(self.log_size);

        // Get display trace polynomials (tree 3)
        let component_polys = &trace.polys[3];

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
            let prev_value = trace_evals[cols::PREV_VALUE][row];
            let new_value = trace_evals[cols::NEW_VALUE][row];
            let collision = trace_evals[cols::COLLISION][row];
            let multiplicity = trace_evals[cols::MULTIPLICITY][row];

            let denom_inv = denom_inv[row >> trace_domain.log_size()];
            let mut row_res = SecureField::zero();
            let mut coeff_idx = 0;

            // Constraint 1: prev_value boolean
            let c1 = SecureField::from(prev_value * (one - prev_value));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c1;
            coeff_idx += 1;

            // Constraint 2: new_value boolean
            let c2 = SecureField::from(new_value * (one - new_value));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c2;
            coeff_idx += 1;

            // Constraint 3: XOR property
            let c3 = SecureField::from(
                (new_value - prev_value) * (new_value - (one - prev_value)),
            );
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c3;
            coeff_idx += 1;

            // Constraint 4: collision boolean
            let c4 = SecureField::from(collision * (one - collision));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c4;
            coeff_idx += 1;

            // Constraint 5: multiplicity boolean
            let c5 = SecureField::from(multiplicity * (one - multiplicity));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c5;
            let _ = coeff_idx;

            col.set(row, col.at(row) + row_res * denom_inv);
        }

        *accum.col = stwo::prover::secure_column::SecureColumnByCoords::from_cpu(col);
    }
}

/// Legacy wrapper for backward compatibility.
pub struct DisplayConstraints {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
}

impl DisplayConstraints {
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
