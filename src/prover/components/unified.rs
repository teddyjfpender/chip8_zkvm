//! Unified CHIP-8 component using FrameworkEval.
//!
//! This component combines CPU, Memory, and Display constraints into a single
//! evaluation structure, enabling proper LogUp coordination across all tables.

use num_traits::{One, Zero};
use stwo_constraint_framework::{EvalAtRow, FrameworkEval};

use crate::prover::columns::{cpu as cpu_cols, memory as mem_cols, display as disp_cols};
use crate::prover::relations::LookupElements;

/// Number of CPU trace columns.
pub const NUM_CPU_COLUMNS: usize = cpu_cols::NUM_COLUMNS;
/// Number of memory trace columns.
pub const NUM_MEMORY_COLUMNS: usize = mem_cols::NUM_COLUMNS;
/// Number of display trace columns.
pub const NUM_DISPLAY_COLUMNS: usize = disp_cols::NUM_COLUMNS;

/// Number of instruction flags for CPU constraints.
pub const NUM_INSTRUCTION_FLAGS: usize = 34;

/// Unified CHIP-8 constraint evaluator.
///
/// Combines constraints for:
/// - CPU instruction execution (42 constraints)
/// - Memory access consistency (via LogUp - planned)
/// - Display pixel operations (via LogUp - planned)
pub struct Chip8Eval {
    pub log_size: u32,
    #[allow(dead_code)]
    pub lookup_elements: LookupElements,
}

impl Chip8Eval {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self {
            log_size,
            lookup_elements,
        }
    }
}

impl FrameworkEval for Chip8Eval {
    fn log_size(&self) -> u32 {
        self.log_size
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + 1
    }

    fn evaluate<E: EvalAtRow>(&self, mut eval: E) -> E {
        // ========================================
        // CPU Trace Columns - MUST READ IN EXACT ORDER
        // ========================================
        // Columns must be read in the same order they appear in the trace
        // (indices 0 through 71)

        // Index 0: CLK (clock cycle)
        let _clk = eval.next_trace_mask();

        // Index 1: PC (program counter before execution)
        let pc = eval.next_trace_mask();

        // Index 2-3: Opcode bytes
        let opcode_hi = eval.next_trace_mask();
        let opcode_lo = eval.next_trace_mask();

        // Index 4-9: Decoded instruction fields
        let n1 = eval.next_trace_mask();
        let x = eval.next_trace_mask();
        let y = eval.next_trace_mask();
        let n = eval.next_trace_mask();
        let kk = eval.next_trace_mask();
        let nnn = eval.next_trace_mask();

        // Index 10-43: Instruction flags (34 flags, IS_CLS through IS_LD_VX_I)
        let mut flags = Vec::with_capacity(NUM_INSTRUCTION_FLAGS);
        for _ in 0..NUM_INSTRUCTION_FLAGS {
            flags.push(eval.next_trace_mask());
        }

        // Index 44-59: Registers V0-VF (16 registers)
        let mut _v_regs = Vec::with_capacity(16);
        for _ in 0..16 {
            _v_regs.push(eval.next_trace_mask());
        }

        // Index 60-66: Other state (I_REG, SP, DT, ST, RNG_STATE, RNG_OUTPUT, KEY_MASK)
        let _i_reg = eval.next_trace_mask();
        let _sp = eval.next_trace_mask();
        let _dt = eval.next_trace_mask();
        let _st = eval.next_trace_mask();
        let _rng_state = eval.next_trace_mask();
        let _rng_output = eval.next_trace_mask();
        let _key_mask = eval.next_trace_mask();

        // Index 67: NEXT_PC
        let next_pc = eval.next_trace_mask();

        // Index 68-71: ALU_CARRY, MEM_OP_COUNT, PIXEL_OP_COUNT, TIMER_TICK
        let _alu_carry = eval.next_trace_mask();
        let _mem_op_count = eval.next_trace_mask();
        let _pixel_op_count = eval.next_trace_mask();
        let _timer_tick = eval.next_trace_mask();

        // ========================================
        // Constants
        // ========================================
        let one = E::F::one();
        let sixteen = E::F::from(stwo::core::fields::m31::M31::from(16u32));
        let two_fifty_six = E::F::from(stwo::core::fields::m31::M31::from(256u32));
        let two = E::F::from(stwo::core::fields::m31::M31::from(2u32));

        // ========================================
        // CPU Decode Constraints (4)
        // ========================================

        // opcode_hi = n1 * 16 + x
        eval.add_constraint(opcode_hi.clone() - (n1.clone() * sixteen.clone() + x.clone()));

        // opcode_lo = y * 16 + n
        eval.add_constraint(opcode_lo.clone() - (y.clone() * sixteen.clone() + n.clone()));

        // kk = opcode_lo
        eval.add_constraint(kk.clone() - opcode_lo.clone());

        // nnn = x * 256 + kk
        eval.add_constraint(nnn.clone() - (x.clone() * two_fifty_six.clone() + kk.clone()));

        // ========================================
        // CPU Boolean Flag Constraints (34)
        // ========================================

        for flag in &flags {
            eval.add_constraint(flag.clone() * (one.clone() - flag.clone()));
        }

        // ========================================
        // CPU One-Hot Constraint (1)
        // ========================================

        let mut flag_sum = E::F::zero();
        for flag in &flags {
            flag_sum = flag_sum + flag.clone();
        }
        eval.add_constraint(flag_sum.clone() * (one.clone() - flag_sum.clone()));

        // ========================================
        // CPU PC Transition Constraints (3)
        // ========================================

        // JP: next_pc = nnn (flag index 2 = IS_JP - IS_CLS)
        let is_jp = flags[cpu_cols::IS_JP - cpu_cols::IS_CLS].clone();
        eval.add_constraint(is_jp.clone() * (next_pc.clone() - nnn.clone()));

        // LD_VX_BYTE: next_pc = pc + 2 (flag index 7 = IS_LD_VX_BYTE - IS_CLS)
        let is_ld_vx_byte = flags[cpu_cols::IS_LD_VX_BYTE - cpu_cols::IS_CLS].clone();
        eval.add_constraint(is_ld_vx_byte.clone() * (next_pc.clone() - pc.clone() - two.clone()));

        // ADD_VX_BYTE: next_pc = pc + 2 (flag index 8 = IS_ADD_VX_BYTE - IS_CLS)
        let is_add_vx_byte = flags[cpu_cols::IS_ADD_VX_BYTE - cpu_cols::IS_CLS].clone();
        eval.add_constraint(is_add_vx_byte.clone() * (next_pc.clone() - pc.clone() - two.clone()));

        // ========================================
        // LogUp Relations (placeholder for future)
        // ========================================
        // Full LogUp would add relations for memory/display consumption here
        // using eval.add_to_relation() with RelationEntry

        eval
    }
}
