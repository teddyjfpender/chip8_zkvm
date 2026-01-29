# STWO Integration

This document describes the STWO AIR scaffold and the path to a complete zkVM implementation.

## Overview

STWO is a circle-STARK proving system that uses the FRI protocol over the M31 (Mersenne-31) field. This crate provides a scaffold for expressing CHIP-8 execution constraints as STWO AIR.

## Enabling STWO

The STWO module is feature-gated:

```bash
# Build with STWO support
cargo build --features stwo

# Run tests with STWO
cargo test --features stwo
```

Dependencies added:
- `stwo` - Core proving system
- `stwo-constraint-framework` - AIR definition utilities

## AIR Scaffold

The scaffold implements `FrameworkEval`:

```rust
pub struct Chip8Air {
    pub log_size: u32,  // Log2 of trace length
}

impl FrameworkEval for Chip8Air {
    fn log_size(&self) -> u32 { self.log_size }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + 1
    }

    fn evaluate<E: EvalAtRow>(&self, eval: E) -> E {
        // TODO: Add constraints here
        eval
    }
}
```

## Trace Column Layout (Design)

A complete implementation would define trace columns for:

### CPU State Columns

| Column | Width | Description |
|--------|-------|-------------|
| `pc` | 16 bits | Program counter |
| `i` | 16 bits | Index register |
| `v0`..`vF` | 8 bits each | General registers |
| `sp` | 4 bits | Stack pointer |
| `dt` | 8 bits | Delay timer |
| `st` | 8 bits | Sound timer |

### Instruction Decode Columns

| Column | Width | Description |
|--------|-------|-------------|
| `opcode` | 16 bits | Fetched instruction |
| `n1` | 4 bits | Opcode nibble 1 |
| `x` | 4 bits | Register index X |
| `y` | 4 bits | Register index Y |
| `n` | 4 bits | Opcode nibble 4 |
| `kk` | 8 bits | Immediate byte |
| `nnn` | 12 bits | Address |

### Instruction Selector Columns

One-hot encoding for instruction type:

| Column | Instruction |
|--------|-------------|
| `is_cls` | 00E0 |
| `is_ret` | 00EE |
| `is_jp` | 1nnn |
| `is_call` | 2nnn |
| ... | ... |

### Memory Interaction Columns

| Column | Description |
|--------|-------------|
| `mem_addr` | Address being accessed |
| `mem_value` | Value read/written |
| `mem_is_write` | Read (0) or write (1) |

## Constraint Types

### Transition Constraints

State evolution per instruction:

```rust
// Example: LD Vx, byte (6xkk)
// Constraint: if is_ld_vx_byte then v[x]_next = kk
eval.add_constraint(
    is_ld_vx_byte * (v_next[x] - kk)
);
```

### Boundary Constraints

Initial and final state:

```rust
// Initial PC = 0x200
eval.add_constraint_first_row(pc - 0x200);

// Final state matches commitment
eval.add_constraint_last_row(pc - final_pc);
```

### Memory Consistency (LogUp)

Permutation argument ensuring memory reads return correct values:

```rust
// CPU memory reads must match memory table entries
eval.evaluate_logup(
    cpu_memory_reads,
    memory_table,
    |row| (row.addr, row.value, row.is_read)
);
```

## Implementation Roadmap

### Phase 1: Basic Execution

1. Define trace column layout
2. Implement instruction decode constraints
3. Implement register update constraints for each opcode
4. Test against native verifier

### Phase 2: Memory

1. Add memory table columns
2. Implement LogUp argument for memory consistency
3. Handle ROM read-only region
4. Handle RAM read-write region

### Phase 3: Display

1. Add display state columns (or use separate table)
2. Implement pixel XOR logic
3. Handle collision detection

### Phase 4: Integration

1. Wire into STWO proving pipeline
2. Implement proof serialization
3. Add benchmarks

## Design Considerations

### Column Count vs. Constraint Degree

Trade-off between:
- More columns = lower degree constraints = faster FFTs
- Fewer columns = smaller commitment = smaller proofs

### Memory Table Size

Options:
- Full 4KB table (wasteful if mostly unused)
- Dynamic table with sorted access (requires sorting argument)
- ROM/RAM split tables

### Instruction Encoding

Options:
- One-hot selectors (35 columns, degree-1 constraints)
- Binary encoding (6 columns, higher-degree decode)
- Hybrid approach

## Testing Against Native Verifier

The native verifier serves as ground truth:

```rust
// Generate trace with native emulator
let trace = Trace::generate(&mut vm, steps, seed)?;

// Verify with native verifier (should pass)
verify_trace(&rom, &trace)?;

// Convert trace to AIR format
let air_trace = trace_to_air_columns(&trace);

// Run AIR constraints (should all be zero)
for row in 0..trace.rows.len() {
    let eval = Chip8Air::new(log_size).evaluate(row_evaluator);
    assert!(eval.all_constraints_zero());
}
```

## Resources

- [STWO Repository](https://github.com/starkware-libs/stwo)
- [Circle STARKs Paper](https://eprint.iacr.org/2024/278)
- [stark-v (RISC-V zkVM)](https://github.com/AntoineFONDEUR/stark-v) - Similar architecture for RISC-V
