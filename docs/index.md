# chip8-stwo-vm Documentation

A CHIP-8 virtual machine with zero-knowledge proof capabilities using the STWO proving system.

## Overview

This crate provides a complete CHIP-8 zkVM implementation with four core capabilities:

1. **CHIP-8 Interpreter** - A standards-compliant CHIP-8 CPU, memory, and display implementation with configurable quirk modes
2. **Trace Generation** - Records per-instruction witness data including memory operations, display updates, RNG bytes, and input state
3. **Native Verification** - Replays traces against ROM to verify execution correctness deterministically
4. **ZK Proving** - Generates and verifies STWO-based zero-knowledge proofs of program execution

The architecture follows the pattern established by [stark-v](https://github.com/AntoineFONDEUR/stark-v) for RISC-V, adapting it for the simpler CHIP-8 instruction set.

## Documentation Index

- [Architecture](./architecture.md) - System design and module organization
- [CHIP-8 Interpreter](./chip8-interpreter.md) - Instruction set and machine state
- [Trace Format](./trace-format.md) - Witness generation and trace structure
- [Verification](./verification.md) - Deterministic trace replay and validation
- [STWO Integration](./stwo-integration.md) - Zero-knowledge proof implementation
- [Configuration](./configuration.md) - Quirk modes and compatibility flags
- [API Reference](./api-reference.md) - Public types and functions

## Quick Start

```bash
# Run a ROM with native trace verification
cargo run --release -- run roms/demo.ch8 --steps 100 --verify

# Generate a ZK proof of execution
cargo run --release --features stwo -- run roms/demo.ch8 --steps 100 --prove

# Both verification modes
cargo run --release --features stwo -- run roms/demo.ch8 --steps 100 --verify --prove
```

## Example Output

```
$ cargo run --features stwo -- run roms/demo.ch8 --steps 32 --prove

Executed 5 steps
Final PC: 0x0208
Final registers: [6, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]

Generating ZK proof...
Proof generated:
  - CPU trace log size: 3
  - Memory trace log size: 4
  - Display trace log size: 1
  - Proof size: 24 bytes
ZK proof verification: OK
Proof written to: proof.bin (200 bytes)
```

## Project Goals

This project demonstrates how to build a zkVM by:

1. **Starting with a native verifier** - The `verify` module implements all constraint logic in plain Rust, making it easy to understand and debug
2. **Capturing complete witness data** - Every non-deterministic input (RNG, keyboard, timers) is recorded for reproducibility
3. **Converting to AIR constraints** - The `prover` module expresses the same logic as algebraic constraints over the M31 field
4. **Using LogUp for memory consistency** - Permutation arguments ensure memory reads return correct values

## Key Concepts

### Trace Tables

The prover uses three AIR tables:

| Table | Columns | Purpose |
|-------|---------|---------|
| CPU | 72 | Instruction execution state |
| Memory | 8 | Sorted memory access log |
| Display | 7 | Pixel update log |

### Verification Levels

1. **Native Verification** (`--verify`) - Replays trace in Rust, checking each step matches expected output. Fast but requires the full trace.

2. **ZK Verification** (`--prove`) - Generates a cryptographic proof that the trace is valid. The proof is much smaller than the trace and can be verified without the trace data.

## License

MIT OR Apache-2.0
