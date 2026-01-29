# chip8-stwo-vm Documentation

A CHIP-8 interpreter with execution trace generation and deterministic verification, designed as a foundation for zero-knowledge proof systems.

## Overview

This crate provides a complete CHIP-8 virtual machine implementation with three core capabilities:

1. **CHIP-8 Interpreter** - A standards-compliant CHIP-8 CPU, memory, and display implementation with configurable quirk modes
2. **Trace Generation** - Records per-instruction witness data including memory operations, display updates, RNG bytes, and input state
3. **Trace Verification** - Replays traces against ROM to verify execution correctness deterministically

The architecture is designed as a stepping stone toward a STWO-based zkVM, where the native verifier logic maps directly to AIR (Algebraic Intermediate Representation) constraints.

## Documentation Index

- [Architecture](./architecture.md) - System design and module organization
- [CHIP-8 Interpreter](./chip8-interpreter.md) - Instruction set and machine state
- [Trace Format](./trace-format.md) - Witness generation and trace structure
- [Verification](./verification.md) - Deterministic trace replay and validation
- [STWO Integration](./stwo-integration.md) - Zero-knowledge proof scaffold
- [Configuration](./configuration.md) - Quirk modes and compatibility flags
- [API Reference](./api-reference.md) - Public types and functions

## Quick Start

```bash
# Run a ROM for 32 steps with verification
cargo run --release -- run roms/demo.ch8 --steps 32 --seed 123 --verify
```

## Project Goals

This project serves as an educational and practical bridge between traditional emulator development and zkVM construction. By implementing a complete native verifier first, developers can:

- Validate their understanding of CHIP-8 semantics
- Identify the exact witness data required for each instruction
- Incrementally port verification logic to AIR constraints
- Test constraint implementations against the native verifier

## License

MIT OR Apache-2.0
