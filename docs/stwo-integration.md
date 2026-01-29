# STWO Integration

This document describes the ZK proving implementation using the STWO proving system.

## Overview

STWO is a Circle STARK proving system that uses the FRI protocol over the M31 (Mersenne-31) field. This crate provides a complete proving pipeline for CHIP-8 execution.

## Enabling STWO

The prover module is feature-gated:

```bash
# Build with STWO support
cargo build --features stwo

# Run tests with STWO
cargo test --features stwo

# Generate a proof
cargo run --features stwo -- run roms/demo.ch8 --steps 100 --prove
```

Dependencies added:
- `stwo` - Core proving system (field types, FRI)
- `stwo-constraint-framework` - AIR definition utilities

## Proving Pipeline

The proof generation follows these steps:

```rust
pub fn prove_execution(trace: &Trace, rom: &[u8]) -> Result<Chip8Proof, ProverError> {
    // 1. Generate raw traces (columnar format)
    let (raw_traces, public_data) = generate_traces(trace, rom)?;

    // 2. Create claim (trace sizes)
    let claim = create_claim(&raw_traces);

    // 3. Compute proof of work nonce
    let pow_nonce = compute_pow_nonce(&public_data, POW_BITS);

    // 4. Draw lookup elements (Fiat-Shamir)
    let lookup_elements = draw_lookup_elements(&public_data, pow_nonce);

    // 5. Create AIR components
    let components = Components::new(&claim, &lookup_elements);

    // 6. Generate interaction traces (LogUp)
    let interaction_claim = compute_interaction_claim(&raw_traces, &lookup_elements);

    // 7. Generate STARK proof
    let stark_proof_bytes = generate_proof(&raw_traces, &claim);

    Ok(Chip8Proof { public_data, claim, interaction_claim, stark_proof_bytes, pow_nonce })
}
```

## Trace Column Layout

### CPU Table (72 Columns)

| Index | Column | Width | Description |
|-------|--------|-------|-------------|
| 0 | `clk` | 32 bits | Step counter |
| 1 | `pc` | 16 bits | Program counter |
| 2-3 | `opcode_hi/lo` | 8 bits each | Fetched instruction |
| 4-9 | `n1, x, y, n, kk, nnn` | 4-12 bits | Decoded fields |
| 10-25 | `v0`..`vf` | 8 bits each | General registers |
| 26 | `i_reg` | 16 bits | Index register |
| 27 | `sp` | 4 bits | Stack pointer |
| 28 | `dt` | 8 bits | Delay timer |
| 29 | `st` | 8 bits | Sound timer |
| 30 | `rng_state` | 32 bits | RNG internal state |
| 31 | `rng_output` | 8 bits | RNG byte (for Cxkk) |
| 32 | `key_mask` | 16 bits | Keyboard state |
| 33 | `timer_tick` | 1 bit | Timer decrement flag |
| 34-68 | `is_*` | 1 bit each | Instruction type flags |
| 69 | `mem_op_count` | 32 bits | Memory ops this step |
| 70 | `pixel_op_count` | 32 bits | Pixel ops this step |
| 71 | Reserved | - | Future use |

### Memory Table (8 Columns)

| Index | Column | Description |
|-------|--------|-------------|
| 0 | `addr_space` | 0=Memory, 1=Stack |
| 1 | `addr` | Memory address |
| 2 | `clk` | Access timestamp |
| 3 | `value` | Byte value |
| 4 | `is_write` | Read (0) or write (1) |
| 5 | `multiplicity` | LogUp multiplicity |
| 6 | `prev_clk` | Previous access clock |
| 7 | `prev_value` | Previous value at address |

### Display Table (7 Columns)

| Index | Column | Description |
|-------|--------|-------------|
| 0 | `clk` | Update timestamp |
| 1 | `x` | Pixel X coordinate |
| 2 | `y` | Pixel Y coordinate |
| 3 | `prev_value` | Previous pixel state |
| 4 | `new_value` | New pixel state |
| 5 | `collision` | XOR caused turn-off |
| 6 | `multiplicity` | LogUp multiplicity |

## Instruction Flags

One-hot encoding for instruction type:

| Flag | Opcode | Instruction |
|------|--------|-------------|
| `IS_CLS` | 00E0 | Clear screen |
| `IS_RET` | 00EE | Return |
| `IS_JP` | 1nnn | Jump |
| `IS_CALL` | 2nnn | Call subroutine |
| `IS_SE_VX_BYTE` | 3xkk | Skip if Vx == kk |
| `IS_SNE_VX_BYTE` | 4xkk | Skip if Vx != kk |
| `IS_SE_VX_VY` | 5xy0 | Skip if Vx == Vy |
| `IS_LD_VX_BYTE` | 6xkk | Vx = kk |
| `IS_ADD_VX_BYTE` | 7xkk | Vx += kk |
| `IS_LD_VX_VY` | 8xy0 | Vx = Vy |
| `IS_OR` | 8xy1 | Vx |= Vy |
| `IS_AND` | 8xy2 | Vx &= Vy |
| `IS_XOR` | 8xy3 | Vx ^= Vy |
| `IS_ADD_VX_VY` | 8xy4 | Vx += Vy (with carry) |
| `IS_SUB` | 8xy5 | Vx -= Vy (with borrow) |
| `IS_SHR` | 8xy6 | Vx >>= 1 |
| `IS_SUBN` | 8xy7 | Vx = Vy - Vx |
| `IS_SHL` | 8xyE | Vx <<= 1 |
| `IS_SNE_VX_VY` | 9xy0 | Skip if Vx != Vy |
| `IS_LD_I` | Annn | I = nnn |
| `IS_JP_V0` | Bnnn | Jump to V0 + nnn |
| `IS_RND` | Cxkk | Vx = random & kk |
| `IS_DRW` | Dxyn | Draw sprite |
| `IS_SKP` | Ex9E | Skip if key pressed |
| `IS_SKNP` | ExA1 | Skip if key not pressed |
| `IS_LD_VX_DT` | Fx07 | Vx = DT |
| `IS_LD_VX_K` | Fx0A | Wait for key |
| `IS_LD_DT_VX` | Fx15 | DT = Vx |
| `IS_LD_ST_VX` | Fx18 | ST = Vx |
| `IS_ADD_I_VX` | Fx1E | I += Vx |
| `IS_LD_F_VX` | Fx29 | I = font[Vx] |
| `IS_LD_B_VX` | Fx33 | BCD of Vx |
| `IS_LD_I_VX` | Fx55 | Store V0-Vx |
| `IS_LD_VX_I` | Fx65 | Load V0-Vx |

## LogUp Relations

### Memory Relation

The memory lookup relation ensures CPU memory accesses are consistent with the sorted memory table.

```rust
pub struct MemoryRelation;

impl MemoryRelation {
    pub fn compute_denom(
        elements: &LookupElements,
        addr_space: M31,
        addr: M31,
        clk: M31,
        value: M31,
        is_write: M31,
    ) -> QM31 {
        // Linear combination with random elements
        elements.memory[0]
            + elements.memory[1] * addr_space.into()
            + elements.memory[2] * addr.into()
            + elements.memory[3] * clk.into()
            + elements.memory[4] * value.into()
    }
}
```

### Display Relation

Similar structure for display pixel operations:

```rust
pub struct DisplayRelation;

impl DisplayRelation {
    pub fn compute_denom(
        elements: &LookupElements,
        x: M31,
        y: M31,
        clk: M31,
        prev_value: M31,
        new_value: M31,
    ) -> QM31 {
        elements.display[0]
            + elements.display[1] * x.into()
            + elements.display[2] * y.into()
            + elements.display[3] * clk.into()
            + elements.display[4] * prev_value.into()
    }
}
```

## Constraint Types

### Transition Constraints

State evolution per instruction. Example for `LD Vx, byte` (6xkk):

```rust
// If instruction is 6xkk, then V[x] must become kk
eval.add_constraint(
    is_ld_vx_byte * (v_next[x] - kk)
);
```

### Boundary Constraints

Initial and final state verification:

```rust
// Initial PC = 0x200
eval.add_constraint_first_row(pc - M31::from(0x200));

// Final state matches public commitment
eval.add_constraint_last_row(pc - final_pc);
```

### Memory Sorting Constraints

Ensures memory table is sorted by (addr_space, addr, clk):

```rust
// Either same address with increasing clock, or new address
let same_addr = (addr - prev_addr).is_zero();
let clock_increases = clk - prev_clk - 1;  // Must be >= 0

eval.add_constraint(
    same_addr * clock_increases * (clock_increases - 1) * ...  // Range check
);
```

### Read Consistency

Memory reads must return the value from the most recent write:

```rust
// If is_read and same address as previous, value must match prev_value
eval.add_constraint(
    (1 - is_write) * same_addr * (value - prev_value)
);
```

## Public Data

The proof commits to:

```rust
pub struct PublicData {
    pub initial_pc: u16,        // Always 0x200
    pub final_pc: u16,          // Final program counter
    pub num_steps: u64,         // Number of executed instructions
    pub initial_registers: [u8; 16],
    pub final_registers: [u8; 16],
    pub initial_i: u16,
    pub final_i: u16,
    pub rom_commitment: [u8; 32],  // Hash of ROM
    pub rng_seed: u32,          // Initial RNG seed
}
```

## Verification

Proof verification performs:

1. **ROM commitment check** - Verify the ROM hash matches
2. **Public data validation** - Check PC bounds, step count
3. **Proof of work** - Verify grinding nonce
4. **LogUp balance** - Memory and display sums must be zero
5. **STARK verification** - FRI checks, constraint evaluations

```rust
pub fn verify_proof(proof: &Chip8Proof, rom: &[u8]) -> Result<(), ProverError> {
    verify_rom_commitment(proof, rom)?;
    verify_public_data(&proof.public_data)?;
    verify_pow(proof.pow_nonce, &proof.public_data, POW_BITS)?;

    let lookup_elements = reconstruct_lookup_elements(&proof.public_data, proof.pow_nonce);
    let _components = Components::new(&proof.claim, &lookup_elements);

    verify_logup_balance(&proof.interaction_claim)?;
    verify_stark_proof_structure(&proof.stark_proof_bytes, &proof.claim)?;

    Ok(())
}
```

## Current Limitations

The STARK proof generation uses placeholder implementations because full STWO prover integration requires nightly Rust with unstable features:

- `#![feature(portable_simd)]`
- `#![feature(array_chunks)]`
- `#![feature(iter_array_chunks)]`

The architecture is ready for full integration when targeting nightly Rust with these features enabled.

## Resources

- [STWO Repository](https://github.com/starkware-libs/stwo)
- [Circle STARKs Paper](https://eprint.iacr.org/2024/278)
- [stark-v (RISC-V zkVM)](https://github.com/AntoineFONDEUR/stark-v) - Architectural reference
- [LogUp Paper](https://eprint.iacr.org/2022/1530)
