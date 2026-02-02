//! Trace generation from WORMS-8 execution.
//!
//! Converts a WORMS-8 `Trace` into columnar format suitable for proving.

use tracing::{info, info_span, instrument};

use crate::worms8::trace::{DisplayOp, MemOpKind, TerrainOp, Trace as Worms8Trace};
use crate::worms8::state::Worms8State;

use super::columns::{self, bool_to_m31, u8_to_m31, u16_to_m31, u32_to_m31};
use super::types::{
    AddressSpace, DisplayOpType, EpochPublicData, TerrainOpType, Worms8Claim, Worms8ProverError,
    Worms8PublicData, M31,
};
use crate::worms8::asm::Epoch;

/// Raw trace data in columnar format.
#[derive(Debug, Clone)]
pub struct Worms8RawTraces {
    /// CPU trace columns.
    pub cpu: Vec<Vec<M31>>,
    /// Memory trace columns.
    pub memory: Vec<Vec<M31>>,
    /// Display trace columns.
    pub display: Vec<Vec<M31>>,
    /// Terrain trace columns.
    pub terrain: Vec<Vec<M31>>,
    /// Log2 sizes of each trace.
    pub cpu_log_size: u32,
    pub memory_log_size: u32,
    pub display_log_size: u32,
    pub terrain_log_size: u32,
}

/// Memory access record for sorting.
#[derive(Debug, Clone)]
struct MemoryAccess {
    addr_space: AddressSpace,
    addr: u32,
    clk: u64,
    value: u8,
    is_write: bool,
}

/// Display access record.
#[derive(Debug, Clone)]
struct DisplayAccess {
    clk: u64,
    x: u16,
    y: u16,
    prev_value: u8,
    new_value: u8,
    op_type: DisplayOpType,
}

/// Terrain operation record.
#[derive(Debug, Clone)]
struct TerrainAccess {
    clk: u64,
    op_type: TerrainOpType,
    x: i16,
    y: i16,
    param1: i16,
    param2: i16,
    pixels_affected: u32,
    material: u8,
}

/// Minimum log size required for SIMD backend (N_LANES = 16).
const MIN_LOG_SIZE: u32 = 4;

/// Generate raw traces from WORMS-8 execution trace.
#[instrument(skip(trace, rom), fields(steps = trace.steps.len()))]
pub fn generate_traces(
    trace: &Worms8Trace,
    rom: &[u8],
) -> Result<(Worms8RawTraces, Worms8PublicData), Worms8ProverError> {
    let num_steps = trace.steps.len();
    if num_steps == 0 {
        return Err(Worms8ProverError::InvalidTrace("Empty trace".to_string()));
    }
    info!("Generating columnar traces from {} steps", num_steps);

    // Calculate log2 sizes (round up to power of 2)
    let cpu_log_size = ((num_steps as f64).log2().ceil() as u32).max(MIN_LOG_SIZE);
    let cpu_size = 1usize << cpu_log_size;

    // Collect all memory, display, and terrain accesses
    let mut memory_accesses = Vec::new();
    let mut display_accesses = Vec::new();
    let mut terrain_accesses = Vec::new();

    // Initialize CPU columns
    let mut cpu_cols = vec![vec![M31::from(0); cpu_size]; columns::cpu::NUM_COLUMNS];

    // Track display state for prev_value (320x200, 8-bit color)
    let mut display_state = vec![0u8; 320 * 200];

    let _fill_span = info_span!("fill_cpu_rows", count = num_steps).entered();
    for (row_idx, step) in trace.steps.iter().enumerate() {
        // Get next PC from next row or final state
        let next_pc = if row_idx + 1 < trace.steps.len() {
            trace.steps[row_idx + 1].state_before.pc
        } else {
            trace.final_state.pc
        };

        fill_cpu_row(
            &mut cpu_cols,
            row_idx,
            step,
            next_pc,
            &mut memory_accesses,
            &mut display_accesses,
            &mut terrain_accesses,
            &mut display_state,
        );
    }

    // Pad CPU trace with dummy rows
    if num_steps < cpu_size {
        let last_state = if let Some(last_step) = trace.steps.last() {
            &last_step.state_before
        } else {
            return Err(Worms8ProverError::InvalidTrace("No steps in trace".to_string()));
        };
        for row_idx in num_steps..cpu_size {
            fill_padding_row(&mut cpu_cols, row_idx, last_state);
        }
    }

    drop(_fill_span);

    // Sort memory accesses by (addr_space, addr, clk)
    {
        let _span = info_span!("sort_memory_accesses", count = memory_accesses.len()).entered();
        memory_accesses.sort_by_key(|a| (a.addr_space as u8, a.addr, a.clk));
    }

    // Build memory trace
    let memory_log_size = if memory_accesses.is_empty() {
        MIN_LOG_SIZE
    } else {
        ((memory_accesses.len() as f64).log2().ceil() as u32).max(MIN_LOG_SIZE)
    };
    let memory_size = 1usize << memory_log_size;
    let mut memory_cols = vec![vec![M31::from(0); memory_size]; columns::memory::NUM_COLUMNS];

    let mut prev_addr: Option<(AddressSpace, u32)> = None;
    let mut prev_clk: u64 = 0;
    let mut prev_value: u8 = 0;

    for (i, access) in memory_accesses.iter().enumerate() {
        let is_new_addr = prev_addr != Some((access.addr_space, access.addr));

        memory_cols[columns::memory::ADDR_SPACE][i] = M31::from(access.addr_space as u32);
        memory_cols[columns::memory::ADDR][i] = u32_to_m31(access.addr);
        memory_cols[columns::memory::CLK][i] = u32_to_m31(access.clk as u32);
        memory_cols[columns::memory::VALUE][i] = u8_to_m31(access.value);
        memory_cols[columns::memory::IS_WRITE][i] = bool_to_m31(access.is_write);
        memory_cols[columns::memory::MULTIPLICITY][i] = M31::from(1);
        memory_cols[columns::memory::PREV_CLK][i] =
            if is_new_addr { M31::from(0) } else { u32_to_m31(prev_clk as u32) };
        memory_cols[columns::memory::PREV_VALUE][i] =
            if is_new_addr { M31::from(0) } else { u8_to_m31(prev_value) };
        memory_cols[columns::memory::IS_FIRST_ACCESS][i] = bool_to_m31(is_new_addr);

        prev_addr = Some((access.addr_space, access.addr));
        prev_clk = access.clk;
        prev_value = access.value;
    }

    // Build display trace
    let display_log_size = if display_accesses.is_empty() {
        MIN_LOG_SIZE
    } else {
        ((display_accesses.len() as f64).log2().ceil() as u32).max(MIN_LOG_SIZE)
    };
    let display_size = 1usize << display_log_size;
    let mut display_cols = vec![vec![M31::from(0); display_size]; columns::display::NUM_COLUMNS];

    for (i, access) in display_accesses.iter().enumerate() {
        display_cols[columns::display::CLK][i] = u32_to_m31(access.clk as u32);
        display_cols[columns::display::X][i] = u16_to_m31(access.x);
        display_cols[columns::display::Y][i] = u16_to_m31(access.y);
        display_cols[columns::display::PREV_VALUE][i] = u8_to_m31(access.prev_value);
        display_cols[columns::display::NEW_VALUE][i] = u8_to_m31(access.new_value);
        display_cols[columns::display::OP_TYPE][i] = M31::from(access.op_type as u32);
        display_cols[columns::display::MULTIPLICITY][i] = M31::from(1);
    }

    // Build terrain trace
    let terrain_log_size = if terrain_accesses.is_empty() {
        MIN_LOG_SIZE
    } else {
        ((terrain_accesses.len() as f64).log2().ceil() as u32).max(MIN_LOG_SIZE)
    };
    let terrain_size = 1usize << terrain_log_size;
    let mut terrain_cols = vec![vec![M31::from(0); terrain_size]; columns::terrain::NUM_COLUMNS];

    for (i, access) in terrain_accesses.iter().enumerate() {
        terrain_cols[columns::terrain::CLK][i] = u32_to_m31(access.clk as u32);
        terrain_cols[columns::terrain::OP_TYPE][i] = M31::from(access.op_type as u32);
        terrain_cols[columns::terrain::X][i] = u32_to_m31(access.x as u32);
        terrain_cols[columns::terrain::Y][i] = u32_to_m31(access.y as u32);
        terrain_cols[columns::terrain::PARAM1][i] = u32_to_m31(access.param1 as u32);
        terrain_cols[columns::terrain::PARAM2][i] = u32_to_m31(access.param2 as u32);
        terrain_cols[columns::terrain::PIXELS_AFFECTED][i] = u32_to_m31(access.pixels_affected);
        terrain_cols[columns::terrain::MATERIAL][i] = u8_to_m31(access.material);
        terrain_cols[columns::terrain::MULTIPLICITY][i] = M31::from(1);
    }

    // Build public data
    let initial_state = &trace.steps[0].state_before;
    let final_state = &trace.final_state;

    // Cryptographic ROM commitment using Blake2s
    use blake2::{Blake2s256, Digest};
    let mut hasher = Blake2s256::new();
    hasher.update(rom);
    let rom_hash: [u8; 32] = hasher.finalize().into();

    let public_data = Worms8PublicData {
        initial_pc: initial_state.pc,
        final_pc: final_state.pc,
        num_steps: num_steps as u64,
        initial_v_registers: initial_state.v,
        final_v_registers: final_state.v,
        initial_x_registers: initial_state.x,
        final_x_registers: final_state.x,
        initial_acc: initial_state.acc,
        final_acc: final_state.acc,
        initial_i: initial_state.i as u32,
        final_i: final_state.i as u32,
        rom_commitment: rom_hash,
        rng_seed: trace.seed,
        terrain_seed: trace.terrain_seed,
    };

    let raw_traces = Worms8RawTraces {
        cpu: cpu_cols,
        memory: memory_cols,
        display: display_cols,
        terrain: terrain_cols,
        cpu_log_size,
        memory_log_size,
        display_log_size,
        terrain_log_size,
    };

    Ok((raw_traces, public_data))
}

/// Fill one row of the CPU trace.
fn fill_cpu_row(
    cols: &mut [Vec<M31>],
    row_idx: usize,
    step: &crate::worms8::trace::StepWitness,
    next_pc: u32,
    memory_accesses: &mut Vec<MemoryAccess>,
    display_accesses: &mut Vec<DisplayAccess>,
    terrain_accesses: &mut Vec<TerrainAccess>,
    display_state: &mut [u8],
) {
    let state = &step.state_before;
    let clk = step.step_number;

    // Basic fields
    cols[columns::cpu::CLK][row_idx] = u32_to_m31(clk as u32);
    cols[columns::cpu::PC][row_idx] = u32_to_m31(state.pc);
    cols[columns::cpu::OPCODE_HI][row_idx] = u8_to_m31((step.opcode >> 8) as u8);
    cols[columns::cpu::OPCODE_LO][row_idx] = u8_to_m31((step.opcode & 0xFF) as u8);

    // Decode opcode fields
    let n1 = ((step.opcode >> 12) & 0xF) as u8;
    let x = ((step.opcode >> 8) & 0xF) as u8;
    let y = ((step.opcode >> 4) & 0xF) as u8;
    let n = (step.opcode & 0xF) as u8;
    let kk = (step.opcode & 0xFF) as u8;
    let nnn = step.opcode & 0xFFF;

    cols[columns::cpu::N1][row_idx] = u8_to_m31(n1);
    cols[columns::cpu::X][row_idx] = u8_to_m31(x);
    cols[columns::cpu::Y][row_idx] = u8_to_m31(y);
    cols[columns::cpu::N][row_idx] = u8_to_m31(n);
    cols[columns::cpu::KK][row_idx] = u8_to_m31(kk);
    cols[columns::cpu::NNN][row_idx] = u16_to_m31(nnn);

    // Standard V registers (V0-VF)
    for i in 0..16 {
        cols[columns::cpu::V0 + i][row_idx] = u8_to_m31(state.v[i]);
    }

    // Extended X registers (X0-X3)
    for i in 0..4 {
        cols[columns::cpu::X0 + i][row_idx] = u16_to_m31(state.x[i]);
    }

    // Accumulator
    cols[columns::cpu::ACC][row_idx] = u16_to_m31(state.acc);

    // Flags
    cols[columns::cpu::FLAG_ZERO][row_idx] = bool_to_m31(state.flags.zero);
    cols[columns::cpu::FLAG_CARRY][row_idx] = bool_to_m31(state.flags.carry);
    cols[columns::cpu::FLAG_NEGATIVE][row_idx] = bool_to_m31(state.flags.negative);
    cols[columns::cpu::FLAG_OVERFLOW][row_idx] = bool_to_m31(state.flags.overflow);

    // Other state
    cols[columns::cpu::I_REG][row_idx] = u32_to_m31(state.i as u32);
    cols[columns::cpu::SP][row_idx] = u8_to_m31(state.sp);
    cols[columns::cpu::DT][row_idx] = u8_to_m31(state.dt);
    cols[columns::cpu::ST][row_idx] = u8_to_m31(state.st);

    // Next PC (from next step's state_before.pc or final_state.pc)
    cols[columns::cpu::NEXT_PC][row_idx] = u32_to_m31(next_pc);

    // Set instruction flags (simplified - set based on n1 for now)
    set_instruction_flags(cols, row_idx, n1, x, y, n, kk);

    // Record memory operations
    for mem_op in &step.mem_ops {
        memory_accesses.push(MemoryAccess {
            addr_space: AddressSpace::Memory,
            addr: mem_op.addr,
            clk,
            value: mem_op.value,
            is_write: matches!(mem_op.kind, MemOpKind::Write),
        });
    }

    // Record display operations
    for disp_op in &step.display_ops {
        let (x, y, prev_value, new_value, op_type) = match disp_op {
            DisplayOp::Clear { color } => {
                // Clear sets all pixels - simplified as single operation
                (0, 0, 0, *color, DisplayOpType::Set)
            }
            DisplayOp::SetPixel { x, y, color } => {
                let idx = (*y as usize) * 320 + (*x as usize);
                let prev = if idx < display_state.len() {
                    display_state[idx]
                } else {
                    0
                };
                if idx < display_state.len() {
                    display_state[idx] = *color;
                }
                (*x, *y, prev, *color, DisplayOpType::Set)
            }
            DisplayOp::Line { x1, y1: _, x2: _, y2: _, color } => {
                // Simplified - record start point only
                (*x1 as u16, 0, 0, *color, DisplayOpType::Set)
            }
            DisplayOp::Rect { x, y, w: _, h: _, color } => {
                (*x, *y, 0, *color, DisplayOpType::Set)
            }
            DisplayOp::Circle { cx, cy, radius: _, color } => {
                (*cx as u16, *cy as u16, 0, *color, DisplayOpType::Set)
            }
            DisplayOp::Fill { x, y, color, pixels_changed: _ } => {
                (*x, *y, 0, *color, DisplayOpType::Set)
            }
            DisplayOp::Blit { x, y, w: _, h: _, src_addr: _ } => {
                (*x, *y, 0, 0, DisplayOpType::Set)
            }
            DisplayOp::SetPalette { index, r: _, g: _, b: _ } => {
                (*index as u16, 0, 0, 0, DisplayOpType::Set)
            }
        };

        display_accesses.push(DisplayAccess {
            clk,
            x,
            y,
            prev_value,
            new_value,
            op_type,
        });
    }

    // Record terrain operations
    for terrain_op in &step.terrain_ops {
        let access = match terrain_op {
            TerrainOp::Explode { cx, cy, radius, pixels_destroyed } => TerrainAccess {
                clk,
                op_type: TerrainOpType::Explode,
                x: *cx,
                y: *cy,
                param1: *radius,
                param2: 0,
                pixels_affected: *pixels_destroyed,
                material: 0,
            },
            TerrainOp::Collapse { x, pixels_moved } => TerrainAccess {
                clk,
                op_type: TerrainOpType::Collapse,
                x: *x as i16,
                y: 0,
                param1: 0,
                param2: 0,
                pixels_affected: *pixels_moved,
                material: 0,
            },
            TerrainOp::Sample { x, y, material } => TerrainAccess {
                clk,
                op_type: TerrainOpType::Sample,
                x: *x,
                y: *y,
                param1: 0,
                param2: 0,
                pixels_affected: 0,
                material: *material,
            },
            TerrainOp::Modify { x, y, material } => TerrainAccess {
                clk,
                op_type: TerrainOpType::Modify,
                x: *x,
                y: *y,
                param1: 0,
                param2: 0,
                pixels_affected: 1,
                material: *material,
            },
            TerrainOp::SetTerrain { x, y, material } => TerrainAccess {
                clk,
                op_type: TerrainOpType::Modify,
                x: *x as i16,
                y: *y as i16,
                param1: 0,
                param2: 0,
                pixels_affected: 1,
                material: *material as u8,
            },
        };
        terrain_accesses.push(access);
    }

    // Operation counts
    cols[columns::cpu::MEM_OP_COUNT][row_idx] = u32_to_m31(step.mem_ops.len() as u32);
    cols[columns::cpu::PIXEL_OP_COUNT][row_idx] = u32_to_m31(step.display_ops.len() as u32);
    cols[columns::cpu::TERRAIN_OP_COUNT][row_idx] = u32_to_m31(step.terrain_ops.len() as u32);

    // Turn number for epoch filtering
    cols[columns::cpu::TURN_NUMBER][row_idx] = u32_to_m31(step.turn_number);
}

/// Set instruction type flags based on opcode.
fn set_instruction_flags(cols: &mut [Vec<M31>], row_idx: usize, n1: u8, x: u8, y: u8, n: u8, _kk: u8) {
    // Clear all standard flags (indices 10-43)
    for flag_col in columns::cpu::IS_CLS..=columns::cpu::IS_LD_VX_I {
        cols[flag_col][row_idx] = M31::from(0);
    }
    // Clear all extended flags (indices 44-73)
    for flag_col in columns::cpu::IS_CLS256..=columns::cpu::IS_NOP_EXT {
        cols[flag_col][row_idx] = M31::from(0);
    }

    let flag_col = match (n1, x, y, n) {
        // Standard CHIP-8 instructions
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
        // Extended WORMS-8 instructions (F0xx)
        (0xF, 0x0, 0x0, 0x0) => columns::cpu::IS_CLS256,
        (0xF, 0x0, 0x0, 0x1) => columns::cpu::IS_SETPAL,
        (0xF, 0x0, 0x0, 0x2) => columns::cpu::IS_PSET,
        (0xF, 0x0, 0x0, 0x3) => columns::cpu::IS_PGET,
        (0xF, 0x0, 0x0, 0x4) => columns::cpu::IS_LINE,
        (0xF, 0x0, 0x0, 0x5) => columns::cpu::IS_CIRCLE,
        (0xF, 0x0, 0x0, 0x6) => columns::cpu::IS_FILL,
        (0xF, 0x0, 0x0, 0x7) => columns::cpu::IS_BLIT,
        (0xF, 0x0, 0x0, 0x8) => columns::cpu::IS_RECT,
        (0xF, 0x0, 0x1, 0x0) => columns::cpu::IS_EXPLODE,
        (0xF, 0x0, 0x1, 0x1) => columns::cpu::IS_COLLAPSE,
        (0xF, 0x0, 0x1, 0x2) => columns::cpu::IS_TSAMPLE,
        (0xF, 0x0, 0x1, 0x3) => columns::cpu::IS_TLINE,
        (0xF, 0x0, 0x2, 0x0) => columns::cpu::IS_SETVEL,
        (0xF, 0x0, 0x2, 0x1) => columns::cpu::IS_ADDVEL,
        (0xF, 0x0, 0x2, 0x2) => columns::cpu::IS_STEP,
        (0xF, 0x0, 0x2, 0x3) => columns::cpu::IS_BOUNCE,
        (0xF, 0x0, 0x3, 0x0) => columns::cpu::IS_ADD16,
        (0xF, 0x0, 0x3, 0x1) => columns::cpu::IS_SUB16,
        (0xF, 0x0, 0x3, 0x2) => columns::cpu::IS_MUL8,
        (0xF, 0x0, 0x3, 0x3) => columns::cpu::IS_DIV16,
        (0xF, 0x0, 0x3, 0x4) => columns::cpu::IS_SIN,
        (0xF, 0x0, 0x3, 0x5) => columns::cpu::IS_COS,
        // Standard F-prefix instructions
        (0xF, _, 0x0, 0x7) => columns::cpu::IS_LD_VX_DT,
        (0xF, _, 0x0, 0xA) => columns::cpu::IS_LD_VX_K,
        (0xF, _, 0x1, 0x5) => columns::cpu::IS_LD_DT_VX,
        (0xF, _, 0x1, 0x8) => columns::cpu::IS_LD_ST_VX,
        (0xF, _, 0x1, 0xE) => columns::cpu::IS_ADD_I_VX,
        (0xF, _, 0x2, 0x9) => columns::cpu::IS_LD_F_VX,
        (0xF, _, 0x5, 0x5) => columns::cpu::IS_LD_I_VX,
        (0xF, _, 0x6, 0x5) => columns::cpu::IS_LD_VX_I,
        _ => return,
    };

    cols[flag_col][row_idx] = M31::from(1);
}

/// Fill a padding row in the CPU trace.
fn fill_padding_row(cols: &mut [Vec<M31>], row_idx: usize, last_state: &Worms8State) {
    cols[columns::cpu::CLK][row_idx] = M31::from(0);
    cols[columns::cpu::PC][row_idx] = u32_to_m31(last_state.pc);

    for i in 0..16 {
        cols[columns::cpu::V0 + i][row_idx] = u8_to_m31(last_state.v[i]);
    }
    for i in 0..4 {
        cols[columns::cpu::X0 + i][row_idx] = u16_to_m31(last_state.x[i]);
    }
    cols[columns::cpu::ACC][row_idx] = u16_to_m31(last_state.acc);
    cols[columns::cpu::I_REG][row_idx] = u32_to_m31(last_state.i as u32);
    cols[columns::cpu::SP][row_idx] = u8_to_m31(last_state.sp);

    // For padding rows, NEXT_PC = PC (no change)
    cols[columns::cpu::NEXT_PC][row_idx] = u32_to_m31(last_state.pc);

    // Padding rows have all instruction flags = 0
}

/// Create the claim from raw traces.
pub fn create_claim(raw: &Worms8RawTraces) -> Worms8Claim {
    Worms8Claim {
        cpu_log_size: raw.cpu_log_size,
        memory_log_size: raw.memory_log_size,
        display_log_size: raw.display_log_size,
        terrain_log_size: raw.terrain_log_size,
    }
}

/// Generate traces for a specific epoch by filtering the full trace.
///
/// This filters the trace to only include steps within the epoch's turn range
/// and generates epoch-specific public data.
///
/// # Arguments
/// * `trace` - Full execution trace
/// * `rom` - ROM bytes
/// * `epoch` - Epoch containing turn range and metadata
///
/// # Returns
/// A tuple of (raw traces, epoch public data) for the epoch.
#[instrument(skip(trace, rom, epoch), fields(epoch_id = epoch.epoch_id, start_turn = epoch.start_turn, end_turn = epoch.end_turn))]
pub fn generate_epoch_traces(
    trace: &Worms8Trace,
    rom: &[u8],
    epoch: &Epoch,
) -> Result<(Worms8RawTraces, EpochPublicData), Worms8ProverError> {
    // Filter steps by turn range
    let epoch_steps: Vec<_> = trace
        .steps
        .iter()
        .filter(|step| step.turn_number >= epoch.start_turn && step.turn_number < epoch.end_turn)
        .cloned()
        .collect();

    if epoch_steps.is_empty() {
        return Err(Worms8ProverError::InvalidTrace(format!(
            "No steps in epoch {} (turns {}-{})",
            epoch.epoch_id, epoch.start_turn, epoch.end_turn
        )));
    }

    // Create a filtered trace for this epoch
    let first_step = &epoch_steps[0];
    let last_step = epoch_steps.last().unwrap();

    // Get state after last step (from next step or final state)
    let state_after_last = trace
        .steps
        .iter()
        .find(|s| s.step_number > last_step.step_number)
        .map(|s| s.state_before.clone())
        .unwrap_or_else(|| trace.final_state.clone());

    // Build a temporary trace for the epoch
    let mut epoch_trace = Worms8Trace::with_terrain_seed(
        trace.seed,
        trace.terrain_seed,
        trace.rom_hash,
        first_step.state_before.clone(),
    );

    for step in &epoch_steps {
        epoch_trace.add_step_only(step.clone());
    }
    epoch_trace.finalize(state_after_last, epoch_steps.len() as u64, trace.winner);

    // Generate raw traces using existing function
    let (raw_traces, base_public_data) = generate_traces(&epoch_trace, rom)?;

    // Create epoch public data
    let epoch_public_data = EpochPublicData {
        epoch_id: epoch.epoch_id,
        start_turn: epoch.start_turn,
        end_turn: epoch.end_turn,
        start_state_hash: epoch.start_state_hash,
        end_state_hash: epoch.end_state_hash,
        prev_proof_hash: epoch.prev_proof_hash,
        input_commitment: epoch.input_commitment,
        base: base_public_data,
    };

    Ok((raw_traces, epoch_public_data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_min_log_size() {
        assert_eq!(MIN_LOG_SIZE, 4);
        assert_eq!(1usize << MIN_LOG_SIZE, 16);
    }
}
