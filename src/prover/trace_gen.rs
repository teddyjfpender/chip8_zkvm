//! Trace generation from CHIP-8 execution.
//!
//! Converts a `Trace` from the emulator into columnar format suitable for proving.

use crate::chip8::{decode, Chip8State};
use crate::chip8::witness::MemOpKind;
use crate::trace::{Trace, TraceRow};

use super::columns::{self, bool_to_m31, u8_to_m31, u16_to_m31, u32_to_m31};
use super::types::{AddressSpace, Claim, M31, ProverError, PublicData};

/// Raw trace data in columnar format.
#[derive(Debug, Clone)]
pub struct RawTraces {
    /// CPU trace columns.
    pub cpu: Vec<Vec<M31>>,
    /// Memory trace columns.
    pub memory: Vec<Vec<M31>>,
    /// Display trace columns.
    pub display: Vec<Vec<M31>>,
    /// Log2 sizes of each trace.
    pub cpu_log_size: u32,
    pub memory_log_size: u32,
    pub display_log_size: u32,
}

/// Memory access record for sorting.
#[derive(Debug, Clone)]
struct MemoryAccess {
    addr_space: AddressSpace,
    addr: u16,
    clk: u64,
    value: u8,
    is_write: bool,
}

/// Display access record.
#[derive(Debug, Clone)]
struct DisplayAccess {
    clk: u64,
    x: u8,
    y: u8,
    prev_value: bool,
    new_value: bool,
}

/// Generate raw traces from execution trace.
pub fn generate_traces(trace: &Trace, rom: &[u8]) -> Result<(RawTraces, PublicData), ProverError> {
    let num_steps = trace.rows.len();
    if num_steps == 0 {
        return Err(ProverError::InvalidTrace("Empty trace".to_string()));
    }

    // Calculate log2 sizes (round up to power of 2)
    let cpu_log_size = ((num_steps as f64).log2().ceil() as u32).max(1);
    let cpu_size = 1usize << cpu_log_size;

    // Collect all memory and display accesses
    let mut memory_accesses = Vec::new();
    let mut display_accesses = Vec::new();

    // Initialize CPU columns
    let mut cpu_cols = vec![vec![M31::from(0); cpu_size]; columns::cpu::NUM_COLUMNS];

    // Track display state for prev_value
    // Support both lo-res (64x32) and hi-res (128x64) modes
    let mut display_state = [[false; 128]; 64];

    for (row_idx, row) in trace.rows.iter().enumerate() {
        // Get next PC from next row or final state
        let next_pc = if row_idx + 1 < trace.rows.len() {
            trace.rows[row_idx + 1].state_before.pc
        } else {
            trace.final_state.pc
        };

        fill_cpu_row(
            &mut cpu_cols,
            row_idx,
            row,
            next_pc,
            &mut memory_accesses,
            &mut display_accesses,
            &mut display_state,
        );
    }

    // Pad CPU trace with dummy rows
    if num_steps < cpu_size {
        let last_state = &trace.rows.last().unwrap().state_before;
        for row_idx in num_steps..cpu_size {
            fill_padding_row(&mut cpu_cols, row_idx, last_state);
        }
    }

    // Sort memory accesses by (addr_space, addr, clk)
    memory_accesses.sort_by_key(|a| (a.addr_space as u8, a.addr, a.clk));

    // Build memory trace
    // Minimum log_size of 4 required for SIMD backend (N_LANES = 16)
    const MIN_LOG_SIZE: u32 = 4;
    let memory_log_size = if memory_accesses.is_empty() {
        MIN_LOG_SIZE
    } else {
        ((memory_accesses.len() as f64).log2().ceil() as u32).max(MIN_LOG_SIZE)
    };
    let memory_size = 1usize << memory_log_size;
    let mut memory_cols = vec![vec![M31::from(0); memory_size]; columns::memory::NUM_COLUMNS];

    let mut prev_addr: Option<(AddressSpace, u16)> = None;
    let mut prev_clk: u64 = 0;
    let mut prev_value: u8 = 0;

    for (i, access) in memory_accesses.iter().enumerate() {
        let is_new_addr = prev_addr != Some((access.addr_space, access.addr));

        memory_cols[columns::memory::ADDR_SPACE][i] = M31::from(access.addr_space as u32);
        memory_cols[columns::memory::ADDR][i] = u16_to_m31(access.addr);
        memory_cols[columns::memory::CLK][i] = u32_to_m31(access.clk as u32);
        memory_cols[columns::memory::VALUE][i] = u8_to_m31(access.value);
        memory_cols[columns::memory::IS_WRITE][i] = bool_to_m31(access.is_write);
        memory_cols[columns::memory::MULTIPLICITY][i] = M31::from(1);
        memory_cols[columns::memory::PREV_CLK][i] =
            if is_new_addr { M31::from(0) } else { u32_to_m31(prev_clk as u32) };
        memory_cols[columns::memory::PREV_VALUE][i] =
            if is_new_addr { M31::from(0) } else { u8_to_m31(prev_value) };
        // IS_FIRST_ACCESS: 1 if this is the first access to this address
        memory_cols[columns::memory::IS_FIRST_ACCESS][i] = bool_to_m31(is_new_addr);

        prev_addr = Some((access.addr_space, access.addr));
        prev_clk = access.clk;
        prev_value = access.value;
    }

    // Build display trace
    // Minimum log_size of 4 required for SIMD backend (N_LANES = 16)
    let display_log_size = if display_accesses.is_empty() {
        MIN_LOG_SIZE
    } else {
        ((display_accesses.len() as f64).log2().ceil() as u32).max(MIN_LOG_SIZE)
    };
    let display_size = 1usize << display_log_size;
    let mut display_cols = vec![vec![M31::from(0); display_size]; columns::display::NUM_COLUMNS];

    for (i, access) in display_accesses.iter().enumerate() {
        display_cols[columns::display::CLK][i] = u32_to_m31(access.clk as u32);
        display_cols[columns::display::X][i] = u8_to_m31(access.x);
        display_cols[columns::display::Y][i] = u8_to_m31(access.y);
        display_cols[columns::display::PREV_VALUE][i] = bool_to_m31(access.prev_value);
        display_cols[columns::display::NEW_VALUE][i] = bool_to_m31(access.new_value);
        display_cols[columns::display::COLLISION][i] =
            bool_to_m31(access.prev_value && !access.new_value);
        display_cols[columns::display::MULTIPLICITY][i] = M31::from(1);
    }

    // Build public data
    let initial_state = &trace.rows[0].state_before;
    let final_state = &trace.final_state;

    // Cryptographic ROM commitment using Blake2s
    use blake2::{Blake2s256, Digest};
    let mut hasher = Blake2s256::new();
    hasher.update(rom);
    let rom_hash: [u8; 32] = hasher.finalize().into();

    let public_data = PublicData {
        initial_pc: initial_state.pc,
        final_pc: final_state.pc,
        num_steps: num_steps as u64,
        initial_registers: initial_state.v,
        final_registers: final_state.v,
        initial_i: initial_state.i,
        final_i: final_state.i,
        rom_commitment: rom_hash,
        rng_seed: trace.seed,
    };

    let raw_traces = RawTraces {
        cpu: cpu_cols,
        memory: memory_cols,
        display: display_cols,
        cpu_log_size,
        memory_log_size,
        display_log_size,
    };

    Ok((raw_traces, public_data))
}

/// Fill one row of the CPU trace.
fn fill_cpu_row(
    cols: &mut [Vec<M31>],
    row_idx: usize,
    row: &TraceRow,
    next_pc: u16,
    memory_accesses: &mut Vec<MemoryAccess>,
    display_accesses: &mut Vec<DisplayAccess>,
    display_state: &mut [[bool; 128]; 64],
) {
    let state = &row.state_before;
    let decoded = decode(row.opcode);

    // Basic fields
    cols[columns::cpu::CLK][row_idx] = u32_to_m31(row.step as u32);
    cols[columns::cpu::PC][row_idx] = u16_to_m31(state.pc);
    cols[columns::cpu::OPCODE_HI][row_idx] = u8_to_m31((row.opcode >> 8) as u8);
    cols[columns::cpu::OPCODE_LO][row_idx] = u8_to_m31((row.opcode & 0xFF) as u8);

    // Decoded fields
    cols[columns::cpu::N1][row_idx] = u8_to_m31(decoded.n1);
    cols[columns::cpu::X][row_idx] = u8_to_m31(decoded.x);
    cols[columns::cpu::Y][row_idx] = u8_to_m31(decoded.y);
    cols[columns::cpu::N][row_idx] = u8_to_m31(decoded.n);
    cols[columns::cpu::KK][row_idx] = u8_to_m31(decoded.kk);
    cols[columns::cpu::NNN][row_idx] = u16_to_m31(decoded.nnn);

    // Registers
    for i in 0..16 {
        cols[columns::cpu::V0 + i][row_idx] = u8_to_m31(state.v[i]);
    }

    // Other state
    cols[columns::cpu::I_REG][row_idx] = u16_to_m31(state.i);
    cols[columns::cpu::SP][row_idx] = u8_to_m31(state.sp);
    cols[columns::cpu::DT][row_idx] = u8_to_m31(state.dt);
    cols[columns::cpu::ST][row_idx] = u8_to_m31(state.st);
    cols[columns::cpu::RNG_STATE][row_idx] = u32_to_m31(row.rng_state_before);
    cols[columns::cpu::KEY_MASK][row_idx] = u16_to_m31(row.witness.key_mask);
    cols[columns::cpu::TIMER_TICK][row_idx] = bool_to_m31(row.witness.timer_tick);

    // RNG output
    if let Some(rng_byte) = row.witness.rng_byte {
        cols[columns::cpu::RNG_OUTPUT][row_idx] = u8_to_m31(rng_byte);
    }

    // Set instruction type flags
    set_instruction_flags(cols, row_idx, decoded.n1, decoded.x, decoded.y, decoded.n);

    // Record memory accesses
    for mem_op in &row.witness.mem_ops {
        memory_accesses.push(MemoryAccess {
            addr_space: AddressSpace::Memory,
            addr: mem_op.addr,
            clk: row.step,
            value: mem_op.value,
            is_write: matches!(mem_op.kind, MemOpKind::Write),
        });
    }

    // Record display accesses
    for pixel_op in &row.witness.pixel_ops {
        let x = pixel_op.x as usize;
        let y = pixel_op.y as usize;
        let prev = display_state[y][x];
        let new = !prev;
        display_state[y][x] = new;

        display_accesses.push(DisplayAccess {
            clk: row.step,
            x: pixel_op.x,
            y: pixel_op.y,
            prev_value: prev,
            new_value: new,
        });
    }

    cols[columns::cpu::MEM_OP_COUNT][row_idx] = u32_to_m31(row.witness.mem_ops.len() as u32);
    cols[columns::cpu::PIXEL_OP_COUNT][row_idx] = u32_to_m31(row.witness.pixel_ops.len() as u32);

    // Set next PC for transition constraints
    cols[columns::cpu::NEXT_PC][row_idx] = u16_to_m31(next_pc);
}

/// Set instruction type flags based on opcode.
fn set_instruction_flags(cols: &mut [Vec<M31>], row_idx: usize, n1: u8, x: u8, y: u8, n: u8) {
    // Clear all flags
    for flag_col in columns::cpu::IS_CLS..=columns::cpu::IS_LD_VX_I {
        cols[flag_col][row_idx] = M31::from(0);
    }

    let flag_col = match (n1, x, y, n) {
        (0x0, 0x0, 0xE, 0x0) => columns::cpu::IS_CLS,
        (0x0, 0x0, 0xE, 0xE) => columns::cpu::IS_RET,
        (0x1, _, _, _) => columns::cpu::IS_JP,
        (0x2, _, _, _) => columns::cpu::IS_CALL,
        (0x3, _, _, _) => columns::cpu::IS_SE_VX_BYTE,
        (0x4, _, _, _) => columns::cpu::IS_SNE_VX_BYTE,
        (0x5, _, _, 0x0) => columns::cpu::IS_SE_VX_VY,
        (0x6, _, _, _) => columns::cpu::IS_LD_VX_BYTE,
        (0x7, _, _, _) => columns::cpu::IS_ADD_VX_BYTE,
        (0x8, _, _, 0x0) => columns::cpu::IS_LD_VX_VY,
        (0x8, _, _, 0x1) => columns::cpu::IS_OR,
        (0x8, _, _, 0x2) => columns::cpu::IS_AND,
        (0x8, _, _, 0x3) => columns::cpu::IS_XOR,
        (0x8, _, _, 0x4) => columns::cpu::IS_ADD_VX_VY,
        (0x8, _, _, 0x5) => columns::cpu::IS_SUB,
        (0x8, _, _, 0x6) => columns::cpu::IS_SHR,
        (0x8, _, _, 0x7) => columns::cpu::IS_SUBN,
        (0x8, _, _, 0xE) => columns::cpu::IS_SHL,
        (0x9, _, _, 0x0) => columns::cpu::IS_SNE_VX_VY,
        (0xA, _, _, _) => columns::cpu::IS_LD_I,
        (0xB, _, _, _) => columns::cpu::IS_JP_V0,
        (0xC, _, _, _) => columns::cpu::IS_RND,
        (0xD, _, _, _) => columns::cpu::IS_DRW,
        (0xE, _, 0x9, 0xE) => columns::cpu::IS_SKP,
        (0xE, _, 0xA, 0x1) => columns::cpu::IS_SKNP,
        (0xF, _, 0x0, 0x7) => columns::cpu::IS_LD_VX_DT,
        (0xF, _, 0x0, 0xA) => columns::cpu::IS_LD_VX_K,
        (0xF, _, 0x1, 0x5) => columns::cpu::IS_LD_DT_VX,
        (0xF, _, 0x1, 0x8) => columns::cpu::IS_LD_ST_VX,
        (0xF, _, 0x1, 0xE) => columns::cpu::IS_ADD_I_VX,
        (0xF, _, 0x2, 0x9) => columns::cpu::IS_LD_F_VX,
        (0xF, _, 0x3, 0x3) => columns::cpu::IS_LD_B_VX,
        (0xF, _, 0x5, 0x5) => columns::cpu::IS_LD_I_VX,
        (0xF, _, 0x6, 0x5) => columns::cpu::IS_LD_VX_I,
        _ => return,
    };

    cols[flag_col][row_idx] = M31::from(1);
}

/// Fill a padding row in the CPU trace.
fn fill_padding_row(cols: &mut [Vec<M31>], row_idx: usize, last_state: &Chip8State) {
    cols[columns::cpu::CLK][row_idx] = M31::from(0);
    cols[columns::cpu::PC][row_idx] = u16_to_m31(last_state.pc);
    cols[columns::cpu::NEXT_PC][row_idx] = u16_to_m31(last_state.pc); // No change for padding

    for i in 0..16 {
        cols[columns::cpu::V0 + i][row_idx] = u8_to_m31(last_state.v[i]);
    }
    cols[columns::cpu::I_REG][row_idx] = u16_to_m31(last_state.i);
    cols[columns::cpu::SP][row_idx] = u8_to_m31(last_state.sp);

    // Padding rows have all instruction flags = 0 (no active instruction)
    // which means sum of flags = 0, satisfying the one-hot constraint (flag_sum * (1 - flag_sum) = 0)
}

/// Create the claim from raw traces.
pub fn create_claim(raw: &RawTraces) -> Claim {
    Claim {
        cpu_log_size: raw.cpu_log_size,
        memory_log_size: raw.memory_log_size,
        display_log_size: raw.display_log_size,
    }
}
