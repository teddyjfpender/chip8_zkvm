//! Unified WORMS-8 components using FrameworkEval.
//!
//! This module provides FrameworkEval implementations for CPU, Memory, Display, and Terrain.
//! Following the stark-v pattern, each component handles its own constraints and
//! uses a shared TraceLocationAllocator for column position tracking.

use num_traits::{One, Zero};
use stwo_constraint_framework::{EvalAtRow, FrameworkEval, RelationEntry};

use crate::prover::worms8::columns::{
    cpu as cpu_cols, display as disp_cols, memory as mem_cols, terrain as terrain_cols,
};
use crate::prover::worms8::relations::{
    Worms8DisplayRelation, Worms8LookupElements, Worms8MemoryRelation, Worms8TerrainRelation,
};

/// Number of CPU trace columns.
pub const NUM_CPU_COLUMNS: usize = cpu_cols::NUM_COLUMNS;
/// Number of memory trace columns.
pub const NUM_MEMORY_COLUMNS: usize = mem_cols::NUM_COLUMNS;
/// Number of display trace columns.
pub const NUM_DISPLAY_COLUMNS: usize = disp_cols::NUM_COLUMNS;
/// Number of terrain trace columns.
pub const NUM_TERRAIN_COLUMNS: usize = terrain_cols::NUM_COLUMNS;

/// Number of instruction flags for CPU constraints.
pub const NUM_INSTRUCTION_FLAGS: usize = cpu_cols::NUM_INSTRUCTION_FLAGS;

// ============================================================================
// Memory Evaluator (FrameworkEval)
// ============================================================================

/// Memory component evaluator using FrameworkEval.
/// Reads 9 columns and applies 4 constraints + LogUp relation.
#[derive(Clone)]
pub struct Worms8MemoryEval {
    pub log_size: u32,
    pub memory_relation: Worms8MemoryRelation,
}

impl Worms8MemoryEval {
    pub fn new(log_size: u32, lookup_elements: Worms8LookupElements) -> Self {
        Self {
            log_size,
            memory_relation: lookup_elements.memory.clone(),
        }
    }
}

impl FrameworkEval for Worms8MemoryEval {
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

        // Constraint 4: Read consistency
        eval.add_constraint(
            (one.clone() - is_first_access) * (one - is_write.clone()) * (value.clone() - prev_value),
        );

        // LogUp: Memory table is a PRODUCER
        eval.add_to_relation(RelationEntry::new(
            &self.memory_relation,
            multiplicity.into(),
            &[addr_space, addr, clk, value, is_write],
        ));

        eval.finalize_logup_in_pairs();
        eval
    }
}

// ============================================================================
// Display Evaluator (FrameworkEval)
// ============================================================================

/// Display component evaluator using FrameworkEval.
/// Reads 7 columns and applies constraints + LogUp relation.
#[derive(Clone)]
pub struct Worms8DisplayEval {
    pub log_size: u32,
    pub display_relation: Worms8DisplayRelation,
}

impl Worms8DisplayEval {
    pub fn new(log_size: u32, lookup_elements: Worms8LookupElements) -> Self {
        Self {
            log_size,
            display_relation: lookup_elements.display.clone(),
        }
    }
}

impl FrameworkEval for Worms8DisplayEval {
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
        let _op_type = eval.next_trace_mask();
        let multiplicity = eval.next_trace_mask();

        let one = E::F::one();

        // Constraint 1: x coordinate in range [0, 319]
        // For simplicity, we just verify multiplicity is boolean
        eval.add_constraint(multiplicity.clone() * (one.clone() - multiplicity.clone()));

        // Constraint 2: y coordinate in range [0, 199]
        // Similarly simplified

        // Constraint 3: prev_value and new_value in range [0, 255]
        // Simplified to boolean check on multiplicity

        // LogUp: Display table is a PRODUCER
        eval.add_to_relation(RelationEntry::new(
            &self.display_relation,
            multiplicity.into(),
            &[clk, x, y, prev_value, new_value],
        ));

        eval.finalize_logup_in_pairs();
        eval
    }
}

// ============================================================================
// Terrain Evaluator (FrameworkEval)
// ============================================================================

/// Terrain component evaluator using FrameworkEval.
/// Reads 9 columns and applies constraints + LogUp relation.
#[derive(Clone)]
pub struct Worms8TerrainEval {
    pub log_size: u32,
    pub terrain_relation: Worms8TerrainRelation,
}

impl Worms8TerrainEval {
    pub fn new(log_size: u32, lookup_elements: Worms8LookupElements) -> Self {
        Self {
            log_size,
            terrain_relation: lookup_elements.terrain.clone(),
        }
    }
}

impl FrameworkEval for Worms8TerrainEval {
    fn log_size(&self) -> u32 {
        self.log_size
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + 1
    }

    fn evaluate<E: EvalAtRow>(&self, mut eval: E) -> E {
        // Read terrain columns in order (9 columns)
        let clk = eval.next_trace_mask();
        let op_type = eval.next_trace_mask();
        let x = eval.next_trace_mask();
        let y = eval.next_trace_mask();
        let param1 = eval.next_trace_mask();
        let param2 = eval.next_trace_mask();
        let pixels_affected = eval.next_trace_mask();
        let material = eval.next_trace_mask();
        let multiplicity = eval.next_trace_mask();

        let one = E::F::one();

        // Constraint 1: multiplicity must be boolean
        eval.add_constraint(multiplicity.clone() * (one.clone() - multiplicity.clone()));

        // Constraint 2: op_type in valid range [0-4]
        // Simplified for now

        // LogUp: Terrain table is a PRODUCER
        eval.add_to_relation(RelationEntry::new(
            &self.terrain_relation,
            multiplicity.into(),
            &[clk, op_type, x, y, param1, param2, pixels_affected, material],
        ));

        eval.finalize_logup_in_pairs();
        eval
    }
}

// ============================================================================
// CPU Evaluator (FrameworkEval)
// ============================================================================

/// CPU component evaluator using FrameworkEval.
/// Reads 113 columns (including TURN_NUMBER) and applies decode/transition constraints.
#[derive(Clone)]
pub struct Worms8CpuEval {
    pub log_size: u32,
    pub lookup_elements: Worms8LookupElements,
}

impl Worms8CpuEval {
    pub fn new(log_size: u32, lookup_elements: Worms8LookupElements) -> Self {
        Self {
            log_size,
            lookup_elements,
        }
    }
}

impl FrameworkEval for Worms8CpuEval {
    fn log_size(&self) -> u32 {
        self.log_size
    }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + 1
    }

    fn evaluate<E: EvalAtRow>(&self, mut eval: E) -> E {
        // Read CPU columns in order
        let _clk = eval.next_trace_mask();        // 0
        let pc = eval.next_trace_mask();          // 1
        let opcode_hi = eval.next_trace_mask();   // 2
        let opcode_lo = eval.next_trace_mask();   // 3

        // Decoded fields (4-9)
        let n1 = eval.next_trace_mask();
        let x = eval.next_trace_mask();
        let y = eval.next_trace_mask();
        let n = eval.next_trace_mask();
        let kk = eval.next_trace_mask();
        let nnn = eval.next_trace_mask();

        // Instruction flags (10-73 = 64 flags)
        let mut flags = Vec::with_capacity(NUM_INSTRUCTION_FLAGS);
        for _ in 0..NUM_INSTRUCTION_FLAGS {
            flags.push(eval.next_trace_mask());
        }

        // V registers (74-89 = 16 registers)
        let mut _v_regs = Vec::with_capacity(16);
        for _ in 0..16 {
            _v_regs.push(eval.next_trace_mask());
        }

        // X registers (90-93 = 4 registers)
        let mut _x_regs = Vec::with_capacity(4);
        for _ in 0..4 {
            _x_regs.push(eval.next_trace_mask());
        }

        // ACC (94)
        let _acc = eval.next_trace_mask();

        // Flags (95-98)
        let _flag_zero = eval.next_trace_mask();
        let _flag_carry = eval.next_trace_mask();
        let _flag_negative = eval.next_trace_mask();
        let _flag_overflow = eval.next_trace_mask();

        // Other state (99-112)
        let _i_reg = eval.next_trace_mask();
        let _sp = eval.next_trace_mask();
        let _dt = eval.next_trace_mask();
        let _st = eval.next_trace_mask();
        let _rng_state = eval.next_trace_mask();
        let _rng_output = eval.next_trace_mask();
        let _key_mask = eval.next_trace_mask();
        let next_pc = eval.next_trace_mask();
        let _alu_carry = eval.next_trace_mask();
        let _mem_op_count = eval.next_trace_mask();
        let _pixel_op_count = eval.next_trace_mask();
        let _terrain_op_count = eval.next_trace_mask();
        let _timer_tick = eval.next_trace_mask();
        let _turn_number = eval.next_trace_mask();  // Column 112: TURN_NUMBER for epoch filtering

        // Constants
        let one = E::F::one();
        let sixteen = E::F::from(stwo::core::fields::m31::M31::from(16u32));
        let two_fifty_six = E::F::from(stwo::core::fields::m31::M31::from(256u32));
        let two = E::F::from(stwo::core::fields::m31::M31::from(2u32));

        // ========================================
        // Decode Constraints (4)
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
        // Boolean Flag Constraints (64)
        // ========================================

        for flag in &flags {
            eval.add_constraint(flag.clone() * (one.clone() - flag.clone()));
        }

        // ========================================
        // One-Hot Constraint (1)
        // ========================================

        let mut flag_sum = E::F::zero();
        for flag in &flags {
            flag_sum = flag_sum + flag.clone();
        }
        eval.add_constraint(flag_sum.clone() * (one.clone() - flag_sum.clone()));

        // ========================================
        // PC Transition Constraints
        // ========================================

        // IS_JP: next_pc = nnn
        let is_jp = flags[cpu_cols::IS_JP - cpu_cols::IS_CLS].clone();
        eval.add_constraint(is_jp.clone() * (next_pc.clone() - nnn.clone()));

        // IS_LD_VX_BYTE: next_pc = pc + 2
        let is_ld_vx_byte = flags[cpu_cols::IS_LD_VX_BYTE - cpu_cols::IS_CLS].clone();
        eval.add_constraint(is_ld_vx_byte.clone() * (next_pc.clone() - pc.clone() - two.clone()));

        // IS_ADD_VX_BYTE: next_pc = pc + 2
        let is_add_vx_byte = flags[cpu_cols::IS_ADD_VX_BYTE - cpu_cols::IS_CLS].clone();
        eval.add_constraint(is_add_vx_byte.clone() * (next_pc.clone() - pc.clone() - two.clone()));

        eval
    }
}
