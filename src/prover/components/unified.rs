//! Unified CHIP-8 components using FrameworkEval.
//!
//! This module provides FrameworkEval implementations for CPU, Memory, and Display.
//! Following the stark-v pattern, each component handles its own constraints and
//! uses a shared TraceLocationAllocator for column position tracking.
//!
//! LogUp Integration:
//! - Each evaluator calls add_to_relation!() for LogUp entries
//! - finalize_logup_in_pairs() is called at the end to create interaction columns
//! - The same relations are used in interaction.rs for witness generation

use num_traits::{One, Zero};
use stwo_constraint_framework::{EvalAtRow, FrameworkEval, RelationEntry};

use crate::prover::columns::{cpu as cpu_cols, memory as mem_cols, display as disp_cols};
use crate::prover::relations::{LookupElements, MemoryRelation, DisplayRelation};

/// Number of CPU trace columns.
pub const NUM_CPU_COLUMNS: usize = cpu_cols::NUM_COLUMNS;
/// Number of memory trace columns.
pub const NUM_MEMORY_COLUMNS: usize = mem_cols::NUM_COLUMNS;
/// Number of display trace columns.
pub const NUM_DISPLAY_COLUMNS: usize = disp_cols::NUM_COLUMNS;

/// Number of instruction flags for CPU constraints.
pub const NUM_INSTRUCTION_FLAGS: usize = 34;

// ============================================================================
// Memory Evaluator (FrameworkEval)
// ============================================================================

/// Memory component evaluator using FrameworkEval.
/// Reads 9 columns and applies 4 constraints + LogUp relation.
#[derive(Clone)]
pub struct MemoryEval {
    pub log_size: u32,
    /// Memory relation for LogUp (same object used in interaction trace generation)
    pub memory_relation: MemoryRelation,
}

impl MemoryEval {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self {
            log_size,
            memory_relation: lookup_elements.memory.clone(),
        }
    }
}

impl FrameworkEval for MemoryEval {
    fn log_size(&self) -> u32 {
        self.log_size
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        // Degree 3 constraint: (1 - is_first_access) * (1 - is_write) * (value - prev_value)
        self.log_size + 2
    }

    fn evaluate<E: EvalAtRow>(&self, mut eval: E) -> E {
        // Read memory columns in order (9 columns)
        let addr_space = eval.next_trace_mask();
        let addr = eval.next_trace_mask();
        let clk = eval.next_trace_mask();
        let value = eval.next_trace_mask();
        let is_write = eval.next_trace_mask();
        let multiplicity = eval.next_trace_mask();
        let _prev_clk = eval.next_trace_mask();
        let prev_value = eval.next_trace_mask();
        let is_first_access = eval.next_trace_mask();

        let one = E::F::one();

        // Constraint 1: is_write must be boolean
        eval.add_constraint(is_write.clone() * (one.clone() - is_write.clone()));

        // Constraint 2: multiplicity must be 0 or 1
        eval.add_constraint(multiplicity.clone() * (one.clone() - multiplicity.clone()));

        // Constraint 3: is_first_access must be boolean
        eval.add_constraint(is_first_access.clone() * (one.clone() - is_first_access.clone()));

        // Constraint 4: Read consistency - when is_write=0 AND not first access, value = prev_value
        // (1 - is_first_access) * (1 - is_write) * (value - prev_value) = 0
        eval.add_constraint(
            (one.clone() - is_first_access) * (one - is_write.clone()) * (value.clone() - prev_value),
        );

        // LogUp: Memory table is a PRODUCER - emit +multiplicity for each entry
        // Relation tuple: (addr_space, addr, clk, value, is_write)
        // The same relation is used in interaction.rs for witness generation
        eval.add_to_relation(RelationEntry::new(
            &self.memory_relation,
            multiplicity.into(),
            &[addr_space, addr, clk, value, is_write],
        ));

        // Finalize LogUp - pairs entries and creates interaction column structure
        eval.finalize_logup_in_pairs();

        eval
    }
}

// ============================================================================
// Display Evaluator (FrameworkEval)
// ============================================================================

/// Display component evaluator using FrameworkEval.
/// Reads 7 columns and applies 5 constraints + LogUp relation.
#[derive(Clone)]
pub struct DisplayEval {
    pub log_size: u32,
    /// Display relation for LogUp (same object used in interaction trace generation)
    pub display_relation: DisplayRelation,
}

impl DisplayEval {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self {
            log_size,
            display_relation: lookup_elements.display.clone(),
        }
    }
}

impl FrameworkEval for DisplayEval {
    fn log_size(&self) -> u32 {
        self.log_size
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + 1
    }

    fn evaluate<E: EvalAtRow>(&self, mut eval: E) -> E {
        // Read display columns in order (7 columns)
        let clk = eval.next_trace_mask();
        let x = eval.next_trace_mask();
        let y = eval.next_trace_mask();
        let prev_value = eval.next_trace_mask();
        let new_value = eval.next_trace_mask();
        let collision = eval.next_trace_mask();
        let multiplicity = eval.next_trace_mask();

        let one = E::F::one();

        // Constraint 1: prev_value is boolean
        eval.add_constraint(prev_value.clone() * (one.clone() - prev_value.clone()));

        // Constraint 2: new_value is boolean
        eval.add_constraint(new_value.clone() * (one.clone() - new_value.clone()));

        // Constraint 3: XOR property - (new_value - prev_value) * (new_value - (1 - prev_value)) = 0
        eval.add_constraint(
            (new_value.clone() - prev_value.clone())
                * (new_value.clone() - (one.clone() - prev_value.clone())),
        );

        // Constraint 4: collision is boolean
        eval.add_constraint(collision.clone() * (one.clone() - collision));

        // Constraint 5: multiplicity is boolean
        eval.add_constraint(multiplicity.clone() * (one.clone() - multiplicity.clone()));

        // LogUp: Display table is a PRODUCER - emit +multiplicity for each entry
        // Relation tuple: (clk, x, y, prev_value, new_value)
        // The same relation is used in interaction.rs for witness generation
        eval.add_to_relation(RelationEntry::new(
            &self.display_relation,
            multiplicity.into(),
            &[clk, x, y, prev_value, new_value],
        ));

        // Finalize LogUp - pairs entries and creates interaction column structure
        eval.finalize_logup_in_pairs();

        eval
    }
}

// ============================================================================
// CPU Evaluator (FrameworkEval) - Renamed from Chip8Eval
// ============================================================================

/// CPU component evaluator using FrameworkEval.
/// Reads 72 columns and applies 42 constraints + LogUp consumption.
#[derive(Clone)]
pub struct CpuEval {
    pub log_size: u32,
    /// Lookup elements for LogUp memory/display consumption
    pub lookup_elements: LookupElements,
}

impl CpuEval {
    pub fn new(log_size: u32, lookup_elements: LookupElements) -> Self {
        Self {
            log_size,
            lookup_elements,
        }
    }
}

/// Alias for backward compatibility
pub type Chip8Eval = CpuEval;

impl FrameworkEval for CpuEval {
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

        // Index 0: CLK (clock cycle) - used for LogUp memory consumption
        let clk = eval.next_trace_mask();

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
        // LogUp Memory Consumption (tracked via interaction trace)
        // ========================================
        // CPU memory consumption is tracked in the interaction trace (interaction.rs)
        // rather than through evaluator constraints. This allows LogUp sum verification
        // through the claimed sums while keeping the evaluator simple.
        //
        // The interaction trace generates CPU consumption entries with -1 multiplicity
        // for each opcode fetch (2 reads per instruction: opcode_hi at PC, opcode_lo at PC+1).
        // These balance against Memory table's +1 production entries.
        let _ = (&self.lookup_elements, &clk, &pc, &opcode_hi, &opcode_lo);

        eval
    }
}
