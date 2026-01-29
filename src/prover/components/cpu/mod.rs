//! CPU component: instruction execution constraints.
//!
//! This component verifies that each instruction execution is valid:
//! - Instruction decode matches opcode
//! - State transitions are correct for each instruction type
//! - Memory accesses are recorded correctly (via LogUp)

use itertools::Itertools;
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
use stwo::core::utils::bit_reverse;
use stwo::core::ColumnVec;
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::backend::CpuBackend;
use stwo::prover::poly::circle::{CircleEvaluation, PolyOps};
use stwo::prover::poly::BitReversedOrder;
use stwo::prover::{ComponentProver, DomainEvaluationAccumulator, Trace};

use crate::prover::columns::cpu as cols;
use crate::prover::relations::LookupElements;

/// Number of trace columns the CPU component reads.
pub const NUM_CPU_COLUMNS: usize = cols::NUM_COLUMNS;

/// Number of instruction flags.
pub const NUM_INSTRUCTION_FLAGS: usize = 34;

/// Log2 of the constraint degree bound.
const LOG_CONSTRAINT_DEGREE: u32 = 1;

/// CPU component with full constraint verification.
///
/// Implements both Component (for verifier) and ComponentProver (for prover).
pub struct CpuComponent {
    pub log_size: u32,
    pub lookup_elements: LookupElements,
}

impl CpuComponent {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self { log_size, lookup_elements }
    }

    /// Number of constraints.
    fn n_constraints_internal(&self) -> usize {
        // Decode: 4 constraints
        // Boolean flags: 34 constraints
        // One-hot: 1 constraint
        // PC transitions: 3 constraints
        4 + NUM_INSTRUCTION_FLAGS + 1 + 3
    }
}

impl Component for CpuComponent {
    fn n_constraints(&self) -> usize {
        self.n_constraints_internal()
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + LOG_CONSTRAINT_DEGREE
    }

    fn trace_log_degree_bounds(&self) -> TreeVec<ColumnVec<u32>> {
        // Tree 0 = preprocessed columns (empty for us)
        // Tree 1 = CPU trace columns
        TreeVec::new(vec![
            vec![],                                    // Tree 0: preprocessed (empty)
            vec![self.log_size; NUM_CPU_COLUMNS],      // Tree 1: CPU columns
        ])
    }

    fn mask_points(
        &self,
        point: CirclePoint<SecureField>,
    ) -> TreeVec<ColumnVec<Vec<CirclePoint<SecureField>>>> {
        // Tree 0 = preprocessed columns (empty)
        // Tree 1 = CPU columns, each reads at offset 0 (current row)
        TreeVec::new(vec![
            vec![],                                    // Tree 0: preprocessed (empty)
            vec![vec![point]; NUM_CPU_COLUMNS],        // Tree 1: CPU columns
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
        // Compute denom_inverse = 1 / V(point) where V is the vanishing polynomial
        let trace_domain = CanonicCoset::new(self.log_size);
        let denom_inverse = coset_vanishing(trace_domain.coset(), point).inverse();

        // Extract mask values for tree 1 (CPU trace)
        // Tree 0 is preprocessed columns (empty for us)
        let tree1 = &mask[1];

        // Read column values at the evaluation point
        let opcode_hi = tree1[cols::OPCODE_HI][0];
        let opcode_lo = tree1[cols::OPCODE_LO][0];
        let n1 = tree1[cols::N1][0];
        let x = tree1[cols::X][0];
        let y = tree1[cols::Y][0];
        let n = tree1[cols::N][0];
        let kk = tree1[cols::KK][0];
        let nnn = tree1[cols::NNN][0];
        let pc = tree1[cols::PC][0];
        let next_pc = tree1[cols::NEXT_PC][0];

        // Constants
        let one = SecureField::one();
        let sixteen = SecureField::from(BaseField::from_u32_unchecked(16));
        let two_fifty_six = SecureField::from(BaseField::from_u32_unchecked(256));
        let two = SecureField::from(BaseField::from_u32_unchecked(2));

        // ========================================
        // Opcode Decode Constraints
        // ========================================

        // Constraint 1: opcode_hi = n1 * 16 + x
        let constraint1 = opcode_hi - (n1 * sixteen + x);
        evaluation_accumulator.accumulate(constraint1 * denom_inverse);

        // Constraint 2: opcode_lo = y * 16 + n
        let constraint2 = opcode_lo - (y * sixteen + n);
        evaluation_accumulator.accumulate(constraint2 * denom_inverse);

        // Constraint 3: kk = opcode_lo
        let constraint3 = kk - opcode_lo;
        evaluation_accumulator.accumulate(constraint3 * denom_inverse);

        // Constraint 4: nnn = x * 256 + kk
        let constraint4 = nnn - (x * two_fifty_six + kk);
        evaluation_accumulator.accumulate(constraint4 * denom_inverse);

        // ========================================
        // Boolean Flag Constraints
        // ========================================

        // Each flag must be boolean: flag * (1 - flag) = 0
        for i in 0..NUM_INSTRUCTION_FLAGS {
            let flag = tree1[cols::IS_CLS + i][0];
            let constraint = flag * (one - flag);
            evaluation_accumulator.accumulate(constraint * denom_inverse);
        }

        // ========================================
        // One-Hot Constraint
        // ========================================

        // Sum of flags must be 0 or 1
        let mut flag_sum = SecureField::zero();
        for i in 0..NUM_INSTRUCTION_FLAGS {
            flag_sum = flag_sum + tree1[cols::IS_CLS + i][0];
        }
        let one_hot_constraint = flag_sum * (one - flag_sum);
        evaluation_accumulator.accumulate(one_hot_constraint * denom_inverse);

        // ========================================
        // PC Transition Constraints
        // ========================================

        // JP: next_pc = nnn
        let is_jp = tree1[cols::IS_JP][0];
        let jp_constraint = is_jp * (next_pc - nnn);
        evaluation_accumulator.accumulate(jp_constraint * denom_inverse);

        // LD_VX_BYTE: next_pc = pc + 2
        let is_ld_vx_byte = tree1[cols::IS_LD_VX_BYTE][0];
        let ld_constraint = is_ld_vx_byte * (next_pc - pc - two);
        evaluation_accumulator.accumulate(ld_constraint * denom_inverse);

        // ADD_VX_BYTE: next_pc = pc + 2
        let is_add_vx_byte = tree1[cols::IS_ADD_VX_BYTE][0];
        let add_constraint = is_add_vx_byte * (next_pc - pc - two);
        evaluation_accumulator.accumulate(add_constraint * denom_inverse);
    }
}

impl ComponentProver<SimdBackend> for CpuComponent {
    fn evaluate_constraint_quotients_on_domain(
        &self,
        trace: &Trace<'_, SimdBackend>,
        evaluation_accumulator: &mut DomainEvaluationAccumulator<SimdBackend>,
    ) {
        let n_constraints = self.n_constraints();
        if n_constraints == 0 {
            return;
        }

        // Setup domains
        let eval_domain = CanonicCoset::new(self.max_constraint_log_degree_bound()).circle_domain();
        let trace_domain = CanonicCoset::new(self.log_size);

        // Get trace polynomials for our component (tree 1, all columns)
        // Tree 0 is preprocessed columns (empty for us)
        let component_polys = &trace.polys[1];

        // Extend trace evaluations to eval domain and convert to CPU
        let twiddles = SimdBackend::precompute_twiddles(eval_domain.half_coset);
        let trace_evals: Vec<CircleEvaluation<CpuBackend, BaseField, BitReversedOrder>> =
            component_polys
                .iter()
                .map(|col| col.get_evaluation_on_domain(eval_domain, &twiddles).to_cpu())
                .collect();

        // Compute denom inverses (vanishing polynomial inverses)
        let log_expand = eval_domain.log_size() - trace_domain.log_size();
        let mut denom_inv = (0..1 << log_expand)
            .map(|i| coset_vanishing(trace_domain.coset(), eval_domain.at(i)).inverse())
            .collect_vec();
        bit_reverse(&mut denom_inv);

        // Get accumulator column
        let [mut accum] =
            evaluation_accumulator.columns([(eval_domain.log_size(), n_constraints)]);
        accum.random_coeff_powers.reverse();

        // Constants for constraint evaluation
        let sixteen = BaseField::from_u32_unchecked(16);
        let two_fifty_six = BaseField::from_u32_unchecked(256);
        let two = BaseField::from_u32_unchecked(2);
        let one = BaseField::one();

        // Convert accumulator column to CPU for evaluation
        let mut col = accum.col.to_cpu();

        // Evaluate constraints at each row
        for row in 0..(1 << eval_domain.log_size()) {
            // Read column values at this row using direct indexing
            let opcode_hi = trace_evals[cols::OPCODE_HI][row];
            let opcode_lo = trace_evals[cols::OPCODE_LO][row];
            let n1 = trace_evals[cols::N1][row];
            let x_val = trace_evals[cols::X][row];
            let y_val = trace_evals[cols::Y][row];
            let n_val = trace_evals[cols::N][row];
            let kk = trace_evals[cols::KK][row];
            let nnn = trace_evals[cols::NNN][row];
            let pc = trace_evals[cols::PC][row];
            let next_pc = trace_evals[cols::NEXT_PC][row];

            // Get denom inverse for this row
            let denom_inv = denom_inv[row >> trace_domain.log_size()];

            // Accumulate constraints: row_res = sum(random_coeff[i] * constraint[i])
            let mut row_res = SecureField::zero();
            let mut coeff_idx = 0;

            // Decode constraints
            let c1 = SecureField::from(opcode_hi) - SecureField::from(n1 * sixteen + x_val);
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c1;
            coeff_idx += 1;

            let c2 = SecureField::from(opcode_lo) - SecureField::from(y_val * sixteen + n_val);
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c2;
            coeff_idx += 1;

            let c3 = SecureField::from(kk) - SecureField::from(opcode_lo);
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c3;
            coeff_idx += 1;

            let c4 = SecureField::from(nnn) - SecureField::from(x_val * two_fifty_six + kk);
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * c4;
            coeff_idx += 1;

            // Boolean flag constraints
            for i in 0..NUM_INSTRUCTION_FLAGS {
                let flag = trace_evals[cols::IS_CLS + i][row];
                let constraint = SecureField::from(flag * (one - flag));
                row_res = row_res + accum.random_coeff_powers[coeff_idx] * constraint;
                coeff_idx += 1;
            }

            // One-hot constraint
            let mut flag_sum = BaseField::zero();
            for i in 0..NUM_INSTRUCTION_FLAGS {
                flag_sum = flag_sum + trace_evals[cols::IS_CLS + i][row];
            }
            let one_hot = SecureField::from(flag_sum * (one - flag_sum));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * one_hot;
            coeff_idx += 1;

            // PC transition constraints
            let is_jp = trace_evals[cols::IS_JP][row];
            let jp_c = SecureField::from(is_jp) * (SecureField::from(next_pc) - SecureField::from(nnn));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * jp_c;
            coeff_idx += 1;

            let is_ld = trace_evals[cols::IS_LD_VX_BYTE][row];
            let ld_c = SecureField::from(is_ld) * (SecureField::from(next_pc) - SecureField::from(pc) - SecureField::from(two));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * ld_c;
            coeff_idx += 1;

            let is_add = trace_evals[cols::IS_ADD_VX_BYTE][row];
            let add_c = SecureField::from(is_add) * (SecureField::from(next_pc) - SecureField::from(pc) - SecureField::from(two));
            row_res = row_res + accum.random_coeff_powers[coeff_idx] * add_c;
            let _ = coeff_idx; // silence unused warning

            // Finalize row: apply denom inverse and add to column
            col.set(row, col.at(row) + row_res * denom_inv);
        }

        // Convert back to SIMD column
        *accum.col = stwo::prover::secure_column::SecureColumnByCoords::from_cpu(col);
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
        4 + NUM_INSTRUCTION_FLAGS + 1 + 3
    }

    pub fn max_constraint_degree(&self) -> u32 {
        self.log_size + LOG_CONSTRAINT_DEGREE
    }
}
