# Trace Format

This document describes the execution trace format used for verification and proof generation.

## Overview

A trace is a complete record of program execution, containing:

- Configuration used during execution
- RNG seed for deterministic replay
- Per-instruction witness data
- Final machine state

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                           WHAT IS A TRACE?                                   │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  A trace captures EVERYTHING needed to verify execution without re-running: │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │                             Trace                                   │    │
│  ├─────────────────────────────────────────────────────────────────────┤    │
│  │                                                                     │    │
│  │  config: Chip8Config      ──  Quirk settings used                  │    │
│  │  seed: u32                ──  Initial RNG state                    │    │
│  │                                                                     │    │
│  │  rows: [                  ──  One entry per instruction:           │    │
│  │    TraceRow { step=0, opcode, state_before, witness, outcome },    │    │
│  │    TraceRow { step=1, opcode, state_before, witness, outcome },    │    │
│  │    TraceRow { step=2, opcode, state_before, witness, outcome },    │    │
│  │    ...                                                              │    │
│  │    TraceRow { step=N, opcode, state_before, witness, outcome },    │    │
│  │  ]                                                                  │    │
│  │                                                                     │    │
│  │  final_state: Chip8State  ──  VM state after last instruction      │    │
│  │  final_rng_state: u32     ──  RNG state after execution            │    │
│  │                                                                     │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
│  Key Property: Given ROM + config + seed + witness data, execution is       │
│  100% deterministic. The trace contains all "external" inputs.              │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Trace Structure

```rust
pub struct Trace {
    pub cfg: Chip8Config,         // Quirk configuration
    pub seed: u32,                // Initial RNG seed
    pub rows: Vec<TraceRow>,      // Per-instruction records
    pub final_state: Chip8State,  // State after all instructions
    pub final_rng_state: u32,     // RNG state after execution
}
```

## Trace Row

Each executed instruction produces one `TraceRow`:

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                            TRACE ROW STRUCTURE                               │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  TraceRow {                                                                  │
│                                                                              │
│      step: u64                 ┐                                            │
│          Instruction index    │  Identifying information                   │
│          (0, 1, 2, ...)       │                                            │
│                               │                                            │
│      opcode: u16              │                                            │
│          The 2-byte opcode    │                                            │
│          fetched from PC      ┘                                            │
│                                                                              │
│      state_before: Chip8State ┐                                            │
│          Complete CPU state   │  State snapshot BEFORE execution           │
│          including PC, regs,  │                                            │
│          I, SP, DT, ST        ┘                                            │
│                                                                              │
│      rng_state_before: u32    ──  RNG internal state before step           │
│                                                                              │
│      witness: StepWitness     ┐                                            │
│          All external inputs  │  Side effects and I/O                      │
│          and observable       │  (see below for details)                   │
│          side effects         ┘                                            │
│                                                                              │
│      outcome: StepOutcome     ──  Continue, WaitForKey, or Halt            │
│                                                                              │
│  }                                                                           │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Step Witness

The witness captures ALL external inputs and observable side effects:

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                          STEP WITNESS STRUCTURE                              │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  StepWitness {                                                               │
│                                                                              │
│      mem_ops: Vec<MemOp>      ┐  Memory read/write operations              │
│          Every memory access  │  Records: kind (R/W), addr, value          │
│          in execution order   ┘                                            │
│                                                                              │
│      pixel_ops: Vec<PixelOp>  ──  Display pixels toggled (DRW only)        │
│          Each pixel XOR'd         Records: x, y coordinates                 │
│                                                                              │
│      rng_byte: Option<u8>     ──  Random byte generated (Cxkk only)        │
│          None for most ops        Proves correct RNG behavior               │
│                                                                              │
│      key_mask: u16            ──  16-bit keyboard state                     │
│          Bit i = key i pressed    Snapshot at step start                    │
│                                                                              │
│      key_consumed: Option<u8> ──  Key stored in Vx (Fx0A completion)       │
│          None unless Fx0A         Records which key was detected            │
│          completed                                                          │
│                                                                              │
│      timer_tick: bool         ──  Whether timers decremented               │
│          true = 60Hz tick         DT/ST decremented if >0                   │
│          occurred                                                           │
│                                                                              │
│  }                                                                           │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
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

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                      MEMORY OPERATION RECORDING ORDER                        │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  1. Opcode Fetch (always 2 reads)                                           │
│     ┌────────────────────────────────────────────────────────────────────┐  │
│     │  Read(PC)   → high byte                                            │  │
│     │  Read(PC+1) → low byte                                             │  │
│     │                                                                    │  │
│     │  Example: PC=0x200, opcode=0xD015                                  │  │
│     │    mem_ops[0] = Read { addr: 0x200, value: 0xD0 }                  │  │
│     │    mem_ops[1] = Read { addr: 0x201, value: 0x15 }                  │  │
│     └────────────────────────────────────────────────────────────────────┘  │
│                                                                              │
│  2. Instruction-Specific Reads                                              │
│     ┌────────────────────────────────────────────────────────────────────┐  │
│     │  DRW Dxyn: Read n bytes of sprite data from I                      │  │
│     │    mem_ops[2..2+n] = Read { addr: I+0..I+n-1, value: sprite[i] }   │  │
│     │                                                                    │  │
│     │  Fx65: Read x+1 registers from memory                              │  │
│     │    mem_ops[2..2+x+1] = Read { addr: I+0..I+x, value: V[i] }        │  │
│     └────────────────────────────────────────────────────────────────────┘  │
│                                                                              │
│  3. Instruction-Specific Writes                                             │
│     ┌────────────────────────────────────────────────────────────────────┐  │
│     │  Fx33: Write BCD digits                                            │  │
│     │    mem_ops[2] = Write { addr: I+0, value: hundreds }               │  │
│     │    mem_ops[3] = Write { addr: I+1, value: tens }                   │  │
│     │    mem_ops[4] = Write { addr: I+2, value: ones }                   │  │
│     │                                                                    │  │
│     │  Fx55: Write x+1 registers to memory                               │  │
│     │    mem_ops[2..2+x+1] = Write { addr: I+i, value: V[i] }            │  │
│     └────────────────────────────────────────────────────────────────────┘  │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Pixel Operations

```rust
pub struct PixelOp {
    pub x: u8,
    pub y: u8,
}
```

Records each pixel position that was toggled during `DRW`. Only toggle positions are recorded - before/after values can be computed from display state.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                           PIXEL OPERATION EXAMPLE                            │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  DRW V0, V1, 1  (V0=5, V1=10, I points to byte 0xF0)                        │
│                                                                              │
│  Sprite byte: 0xF0 = 1111 0000                                              │
│                      │││└──── bit 4: pixel at x+4 (OFF, not toggled)        │
│                      ││└───── bit 5: pixel at x+3 (OFF, not toggled)        │
│                      │└────── bit 6: pixel at x+2 (OFF, not toggled)        │
│                      └─────── bit 7: pixel at x+1 (OFF, not toggled)        │
│                                                                              │
│  Only SET bits cause toggles, so pixel_ops records:                         │
│                                                                              │
│    pixel_ops = [                                                            │
│      PixelOp { x: 5,  y: 10 },  // bit 7 (leftmost)                        │
│      PixelOp { x: 6,  y: 10 },  // bit 6                                   │
│      PixelOp { x: 7,  y: 10 },  // bit 5                                   │
│      PixelOp { x: 8,  y: 10 },  // bit 4                                   │
│    ]                                                                        │
│                                                                              │
│  Bits 3-0 are 0, so no toggles at x=9,10,11,12                             │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Witness Data by Instruction

| Instruction | Opcode | Memory Ops | Pixel Ops | RNG | Key State |
|-------------|--------|------------|-----------|-----|-----------|
| Most | varies | 2R (fetch) | - | - | snapshot |
| DRW | Dxyn | 2R + nR (sprite) | toggle list | - | snapshot |
| RND | Cxkk | 2R (fetch) | - | byte | snapshot |
| LD Vx, K | Fx0A | 2R (fetch) | - | - | key index |
| LD B, Vx | Fx33 | 2R + 3W (BCD) | - | - | snapshot |
| LD [I], Vx | Fx55 | 2R + (x+1)W | - | - | snapshot |
| LD Vx, [I] | Fx65 | 2R + (x+1)R | - | - | snapshot |

## Trace Generation Example

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                       TRACE GENERATION WALKTHROUGH                           │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  ROM at 0x200:  6005  A300  D015                                            │
│                 │     │     └── DRW V0, V1, 5 (draw 5-byte sprite)          │
│                 │     └──────── LD I, 0x300 (set index register)            │
│                 └────────────── LD V0, 5 (set V0 to 5)                       │
│                                                                              │
│  ═══════════════════════════════════════════════════════════════════════    │
│  STEP 0: LD V0, 5 (opcode 0x6005)                                           │
│  ═══════════════════════════════════════════════════════════════════════    │
│                                                                              │
│  state_before:                                                              │
│    pc=0x200, v=[0,0,0,...], i=0x000, sp=0, dt=0, st=0                       │
│                                                                              │
│  witness:                                                                   │
│    mem_ops: [                                                               │
│      Read { addr: 0x200, value: 0x60 },   // fetch hi                      │
│      Read { addr: 0x201, value: 0x05 },   // fetch lo                      │
│    ]                                                                        │
│    pixel_ops: []                                                            │
│    rng_byte: None                                                           │
│    key_mask: 0x0000                                                         │
│    timer_tick: false                                                        │
│                                                                              │
│  outcome: Continue                                                          │
│                                                                              │
│  ═══════════════════════════════════════════════════════════════════════    │
│  STEP 1: LD I, 0x300 (opcode 0xA300)                                        │
│  ═══════════════════════════════════════════════════════════════════════    │
│                                                                              │
│  state_before:                                                              │
│    pc=0x202, v=[5,0,0,...], i=0x000, sp=0, dt=0, st=0                       │
│          ↑    ↑                                                             │
│          │    └── V0 changed by previous instruction                       │
│          └─────── PC advanced by 2                                         │
│                                                                              │
│  witness:                                                                   │
│    mem_ops: [                                                               │
│      Read { addr: 0x202, value: 0xA3 },                                    │
│      Read { addr: 0x203, value: 0x00 },                                    │
│    ]                                                                        │
│    pixel_ops: []                                                            │
│                                                                              │
│  outcome: Continue                                                          │
│                                                                              │
│  ═══════════════════════════════════════════════════════════════════════    │
│  STEP 2: DRW V0, V1, 5 (opcode 0xD015)                                      │
│  ═══════════════════════════════════════════════════════════════════════    │
│                                                                              │
│  state_before:                                                              │
│    pc=0x204, v=[5,0,0,...], i=0x300, sp=0, dt=0, st=0                       │
│                               ↑                                             │
│                               └── I changed by previous instruction        │
│                                                                              │
│  witness:                                                                   │
│    mem_ops: [                                                               │
│      Read { addr: 0x204, value: 0xD0 },  // fetch                          │
│      Read { addr: 0x205, value: 0x15 },                                    │
│      Read { addr: 0x300, value: 0xF0 },  // sprite byte 0                  │
│      Read { addr: 0x301, value: 0x90 },  // sprite byte 1                  │
│      Read { addr: 0x302, value: 0xF0 },  // sprite byte 2                  │
│      Read { addr: 0x303, value: 0x90 },  // sprite byte 3                  │
│      Read { addr: 0x304, value: 0x90 },  // sprite byte 4                  │
│    ]                                                                        │
│    pixel_ops: [                                                             │
│      // Row 0 (0xF0 = ████░░░░)                                            │
│      (5,0), (6,0), (7,0), (8,0),                                           │
│      // Row 1 (0x90 = █░░█░░░░)                                            │
│      (5,1), (8,1),                                                         │
│      // ... etc for all toggled pixels                                     │
│    ]                                                                        │
│                                                                              │
│  outcome: Continue                                                          │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Trace Generation API

```rust
use chip8_stwo_vm::chip8::{Chip8, Chip8Config};
use chip8_stwo_vm::trace::Trace;

// Standard execution
let mut vm = Chip8::with_seed(Chip8Config::default(), 0xC0FFEE);
vm.load_rom(&rom_bytes);
let trace = Trace::generate(&mut vm, max_steps, seed)?;

// With recorded inputs (for interactive gameplay replay)
let trace = Trace::generate_with_inputs(&mut vm, steps, seed, &recorded_inputs)?;
```

## Trace Properties

### Completeness

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                           TRACE COMPLETENESS                                 │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  The trace is COMPLETE if it contains all data needed for verification:     │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  Given: ROM bytes + Trace                                           │    │
│  │                                                                     │    │
│  │  Can derive:                                                        │    │
│  │    ✓ Initial state (PC=0x200, registers=0, from ROM+config)        │    │
│  │    ✓ State after each instruction (from witness)                   │    │
│  │    ✓ Memory contents at any point (from mem_ops)                   │    │
│  │    ✓ Display contents at any point (from pixel_ops)                │    │
│  │    ✓ RNG output sequence (from rng_byte fields)                    │    │
│  │    ✓ Input state at each step (from key_mask)                      │    │
│  │                                                                     │    │
│  │  No external data needed during verification!                       │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Determinism

Given identical inputs, the trace is identical:

| Input | Affects |
|-------|---------|
| ROM bytes | Program code and data |
| Config | Quirk behavior (shifts, I increment, etc.) |
| Seed | RNG sequence |
| Key inputs (key_mask) | Conditional behavior |
| Timer ticks (timer_tick) | Timer decrements |

This is essential for zkVM: prover and verifier must agree exactly.

### Size Considerations

Trace size scales with:

| Factor | Impact |
|--------|--------|
| Step count | Linear - one TraceRow per instruction |
| Memory ops per step | Variable - DRW/Fx55/Fx65 have more |
| Pixel toggles per DRW | Variable - depends on sprite content |

For a 1000-step trace:
- ~1000 TraceRows
- ~2000+ memory operations (minimum 2 per step for fetch)
- Variable pixel operations (0 to thousands)

## Input Recording

For interactive gameplay, inputs are recorded separately:

```rust
pub struct InputRecording {
    pub events: Vec<InputEvent>,
    pub timer_rate: u32,  // Steps between timer ticks
}

pub struct InputEvent {
    pub step: u64,        // When the event occurred
    pub key: u8,          // Which key (0-15)
    pub pressed: bool,    // Press or release
}
```

This allows deterministic replay:

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                          INPUT RECORDING FLOW                                │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  PLAY SESSION:                                                              │
│  ─────────────                                                              │
│    Step 0:    [no input]                                                    │
│    Step 150:  Key 5 pressed      → record InputEvent(150, 5, true)         │
│    Step 200:  Key 5 released     → record InputEvent(200, 5, false)        │
│    Step 500:  Key 2 pressed      → record InputEvent(500, 2, true)         │
│    Step 600:  Key 2 released     → record InputEvent(600, 2, false)        │
│    Step 1000: User presses ESC   → end session                             │
│                                                                              │
│  REPLAY FOR PROOF:                                                          │
│  ─────────────────                                                          │
│    Fresh VM created with same seed                                          │
│    For each step 0..1000:                                                   │
│      - Apply any InputEvents at this step                                  │
│      - Execute instruction                                                  │
│      - Capture witness                                                      │
│                                                                              │
│    Result: Identical trace to original play session                         │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Usage in Verification

The verifier uses the trace to replay and check execution:

```rust
use chip8_stwo_vm::verify::verify_trace;

// Load trace and ROM
let trace: Trace = /* ... */;
let rom: &[u8] = /* ... */;

// Verify returns Ok(()) or Err with details
match verify_trace(rom, &trace) {
    Ok(()) => println!("Trace valid!"),
    Err(e) => println!("Verification failed: {}", e),
}
```

See [Verification](./verification.md) for the full verification algorithm.

## CLI Usage

```bash
# Generate and verify a trace
cargo run --release -- run roms/demo.ch8 --steps 1000 --verify

# Output includes trace statistics
# Executed 1000 steps in 0.02s (50.00 kHz trace generation)
# Final PC: 0x0234
# Final registers: [0, 5, 10, ...]
# Native trace verification: OK
```
