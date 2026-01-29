# Architecture

This document describes the system architecture and module organization of chip8-stwo-vm.

## Module Structure

```
src/
├── lib.rs              # Crate root, module exports
├── main.rs             # CLI binary
├── chip8/              # CHIP-8 interpreter
│   ├── mod.rs          # Module exports
│   ├── config.rs       # Compatibility flags
│   ├── state.rs        # CPU registers and stack
│   ├── memory.rs       # 4KiB RAM and font data
│   ├── display.rs      # 64x32 monochrome framebuffer
│   ├── instr.rs        # Instruction decoding
│   ├── vm.rs           # Execution core
│   ├── witness.rs      # Per-step witness events
│   └── rng.rs          # Deterministic PRNG
├── trace/
│   └── mod.rs          # Trace generation
├── verify.rs           # Native trace verifier
└── stwo_air.rs         # STWO AIR scaffold (feature-gated)
```

## Design Principles

### Determinism

Every aspect of execution is deterministic given the same inputs:

- ROM bytes
- RNG seed
- Key input state per step
- Timer tick decisions per step

This determinism is essential for zkVM applications where a prover must reproduce the exact execution a verifier will check.

### Witness Completeness

The witness format captures all non-deterministic or external inputs:

| Input Type | Witness Field | Description |
|------------|---------------|-------------|
| Randomness | `rng_byte` | Byte used by `Cxkk` instruction |
| Input | `key_mask` | 16-bit keyboard state |
| Input | `key_consumed` | Key index for `Fx0A` completion |
| Time | `timer_tick` | Whether 60Hz tick occurred |

### Separation of Concerns

The architecture cleanly separates:

1. **Execution** (`chip8` module) - Pure CHIP-8 semantics
2. **Recording** (`trace` module) - Witness capture during execution
3. **Verification** (`verify` module) - Constraint checking
4. **Proving** (`stwo_air` module) - ZK circuit definition

This separation allows each layer to be developed and tested independently.

## Data Flow

```
┌─────────┐     ┌─────────┐     ┌─────────┐
│   ROM   │────▶│  Chip8  │────▶│  Trace  │
└─────────┘     │   VM    │     │  (rows) │
                └─────────┘     └────┬────┘
                     ▲               │
                     │               ▼
                ┌────┴────┐     ┌─────────┐
                │ Witness │◀────│ Verify  │
                │  Input  │     │         │
                └─────────┘     └─────────┘
```

1. **Generation Phase**: The VM executes the ROM, recording witness data for each instruction
2. **Verification Phase**: A fresh VM replays the trace, using recorded witness inputs, and checks all outputs match

## Memory Layout

CHIP-8 uses a 4KiB address space:

| Range | Size | Purpose |
|-------|------|---------|
| `0x000-0x04F` | 80 bytes | Reserved (interpreter area) |
| `0x050-0x09F` | 80 bytes | Built-in font sprites (0-F) |
| `0x0A0-0x1FF` | 352 bytes | Reserved |
| `0x200-0xFFF` | 3,584 bytes | Program ROM and RAM |

Programs are loaded at `0x200` (512), which is also the initial PC value.

## State Components

### CPU State (`Chip8State`)

| Field | Type | Description |
|-------|------|-------------|
| `pc` | `u16` | Program counter |
| `i` | `u16` | Index register |
| `v[16]` | `[u8; 16]` | General-purpose registers V0-VF |
| `sp` | `u8` | Stack pointer |
| `stack[16]` | `[u16; 16]` | Call stack |
| `dt` | `u8` | Delay timer |
| `st` | `u8` | Sound timer |

### Display State

- 64x32 monochrome pixels
- Packed representation: 32 rows of 64-bit words
- XOR-based sprite drawing with collision detection

### RNG State

- XorShift32 algorithm
- 32-bit internal state
- Deterministic given initial seed

## Execution Model

Each `step()` call:

1. Records initial state in witness
2. Fetches 2-byte opcode at PC (records memory reads)
3. Decodes and executes instruction
4. Records any side effects (memory writes, pixel toggles, RNG usage)
5. Optionally decrements timers
6. Returns outcome: `Continue`, `WaitForKey`, or `Halt`

The verifier replays this exact sequence, checking that recorded witness data matches fresh execution.
