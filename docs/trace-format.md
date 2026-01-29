# Trace Format

This document describes the execution trace format used for verification and proof generation.

## Overview

A trace is a complete record of program execution, containing:

- Configuration used during execution
- RNG seed
- Per-instruction witness data
- Final machine state

The trace contains all information needed to deterministically verify execution without re-executing the ROM.

## Trace Structure

```rust
pub struct Trace {
    pub cfg: Chip8Config,      // Quirk configuration
    pub seed: u32,             // Initial RNG seed
    pub rows: Vec<TraceRow>,   // Per-instruction records
    pub final_state: Chip8State,
    pub final_rng_state: u32,
}
```

## Trace Row

Each executed instruction produces one `TraceRow`:

```rust
pub struct TraceRow {
    pub step: u64,                   // Instruction index (0-based)
    pub opcode: u16,                 // Fetched opcode
    pub state_before: Chip8State,    // CPU state before execution
    pub rng_state_before: u32,       // RNG state before execution
    pub witness: StepWitness,        // Side effects and inputs
    pub outcome: StepOutcome,        // Continue, WaitForKey, or Halt
}
```

## Step Witness

The witness captures all external inputs and observable side effects:

```rust
pub struct StepWitness {
    pub mem_ops: Vec<MemOp>,      // Memory reads and writes
    pub pixel_ops: Vec<PixelOp>,  // Display pixel toggles
    pub rng_byte: Option<u8>,     // RNG output (for Cxkk)
    pub key_mask: u16,            // Keyboard state (16 keys)
    pub key_consumed: Option<u8>, // Key index (for Fx0A)
    pub timer_tick: bool,         // Whether timers decremented
}
```

### Memory Operations

```rust
pub enum MemOpKind {
    Read,
    Write,
}

pub struct MemOp {
    pub kind: MemOpKind,
    pub addr: u16,
    pub value: u8,
}
```

Memory operations are recorded in execution order:

1. Opcode fetch (2 reads)
2. Instruction-specific reads (e.g., sprite data)
3. Instruction-specific writes (e.g., BCD output)

### Pixel Operations

```rust
pub struct PixelOp {
    pub x: u8,
    pub y: u8,
}
```

Records each pixel that was toggled during `DRW`. Note: only toggle positions are recorded, not before/after values (those can be computed from display state).

## Witness Data by Instruction

| Instruction | Memory Ops | Pixel Ops | RNG | Key Mask | Key Consumed |
|-------------|------------|-----------|-----|----------|--------------|
| Most | 2R (fetch) | - | - | snapshot | - |
| `Dxyn` | 2R + nR (sprite) | toggle list | - | snapshot | - |
| `Cxkk` | 2R (fetch) | - | byte | snapshot | - |
| `Fx0A` | 2R (fetch) | - | - | snapshot | key index |
| `Fx33` | 2R + 3W (BCD) | - | - | snapshot | - |
| `Fx55` | 2R + (x+1)W | - | - | snapshot | - |
| `Fx65` | 2R + (x+1)R | - | - | snapshot | - |

## Trace Generation

Traces are generated using `Trace::generate()`:

```rust
let mut vm = Chip8::with_seed(cfg, seed);
vm.load_rom(&rom);

let trace = Trace::generate(&mut vm, max_steps, seed)?;
```

The generator:

1. Initializes the VM with the given seed
2. Executes up to `max_steps` instructions
3. Records state and witness for each step
4. Stops early on `Halt` outcome
5. Captures final state

## Trace Properties

### Completeness

The trace contains all data needed for verification:

- Initial state is implicit (known from ROM + seed)
- Each row contains state transitions
- No external data needed during verification

### Determinism

Given identical inputs (ROM, seed, key inputs, timer ticks), the trace is identical. This is essential for zkVM applications.

### Size Considerations

Trace size scales with:

- Number of executed steps
- Memory operations per instruction (varies by opcode)
- Pixel toggles per draw call (varies by sprite content)

For zkVM applications, the trace would typically be committed to via Merkle tree or polynomial commitment, not stored in full.

## Example Trace

For a simple program that loads a value and draws a sprite:

```
Step 0: opcode=0x6005 (LD V0, 5)
  state_before: pc=0x200, v[0]=0, ...
  mem_ops: [R@0x200=0x60, R@0x201=0x05]
  outcome: Continue

Step 1: opcode=0xA300 (LD I, 0x300)
  state_before: pc=0x202, v[0]=5, ...
  mem_ops: [R@0x202=0xA3, R@0x203=0x00]
  outcome: Continue

Step 2: opcode=0xD001 (DRW V0, V0, 1)
  state_before: pc=0x204, v[0]=5, i=0x300, ...
  mem_ops: [R@0x204=0xD0, R@0x205=0x01, R@0x300=0xF0]
  pixel_ops: [(5,5), (6,5), (7,5), (8,5)]
  outcome: Continue
```

## Usage in Verification

The verifier uses the trace to:

1. Reconstruct initial state from ROM + seed
2. For each row:
   - Verify state matches `state_before`
   - Apply key mask from witness
   - Execute instruction
   - Verify witness matches fresh execution
3. Verify final state matches trace

See [Verification](./verification.md) for details.
