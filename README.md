# chip8-stwo-vm

A CHIP-8 virtual machine with zero-knowledge proof capabilities using the STWO proving system.

This project implements a complete zkVM for CHIP-8, allowing you to generate cryptographic proofs that a program executed correctly without revealing the execution trace. Play games interactively and prove your gameplay!

## Features

- **CHIP-8 Interpreter** - Complete implementation of all 35 CHIP-8 opcodes
- **SUPER-CHIP Support** - Hi-res mode (128x64), 16x16 sprites, scroll instructions
- **XO-CHIP Support** - 64KB memory, 2 display planes, additional instructions
- **Interactive Play Mode** - Play games with keyboard input, then prove execution
- **Execution Traces** - Records per-instruction witness data (memory ops, display updates, RNG, input)
- **Native Verification** - Deterministic trace replay to validate execution correctness
- **ZK Proving** - STWO-based zero-knowledge proofs of program execution
- **Configurable Quirks** - Support for various CHIP-8 implementation variants

## Quick Start

```bash
# Run a ROM with native trace verification
cargo run --release -- run roms/demo.ch8 --steps 100 --verify

# Generate a ZK proof of execution
cargo run --release --features stwo -- run roms/demo.ch8 --steps 100 --prove

# Play pong and prove it
cargo run --features "ui,stwo" --release -- play roms/pong.ch8 --speed 500 --prove

# Play a game interactively and prove it
cargo run --release --features "ui,stwo" -- play roms/snake/snake.ch8 --prove

# Play XO-CHIP game (t8nks)
cargo run --release --features "ui,stwo" -- play roms/t8nks/t8nks.ch8 --xochip --prove
```

## CLI Usage

```
chip8-stwo-vm - CHIP-8 VM with ZK proving capabilities

USAGE:
  chip8-stwo-vm run <rom.ch8> [OPTIONS]
  chip8-stwo-vm play <rom.ch8> [OPTIONS]

COMMANDS:
  run            Execute ROM non-interactively (no keyboard input)
  play           Play ROM interactively, then generate proof (requires --features ui)

OPTIONS:
  --steps N      Execute N instructions (default: 1000 for run, unlimited for play)
  --seed S       RNG seed (default: 0xC0FFEE)
  --xochip       Enable XO-CHIP mode (64KB memory, hi-res display, etc.)
  --verify       Verify trace after execution (native verifier)
  --prove        Generate ZK proof (requires --features stwo)
  --proof FILE   Write proof to FILE (default: proof.bin)
  --speed N      CPU speed in Hz for play mode (default: 700)
```

## Interactive Play Mode

The `play` command opens a window where you can play CHIP-8 games. When you're done (press ESC), the system replays your inputs deterministically and generates a ZK proof.

### How It Works

```
+------------------------------------------------------------------+
|  1. PLAY                                                         |
|     - Window opens with CHIP-8 display                           |
|     - You play using keyboard (1234/QWER/ASDF/ZXCV)              |
|     - All key events are recorded with step numbers              |
|     - Press ESC when done                                        |
+------------------------------------------------------------------+
|  2. REPLAY                                                       |
|     - Fresh VM is created with same seed                         |
|     - Recorded inputs are replayed deterministically             |
|     - Execution trace is generated                               |
+------------------------------------------------------------------+
|  3. PROVE                                                        |
|     - STWO generates STARK proof of the trace                    |
|     - Proof verifies the exact gameplay happened                 |
|     - Proof written to proof.bin                                 |
+------------------------------------------------------------------+
```

### Keyboard Mapping

```
CHIP-8 Keypad:    Your Keyboard:
+---+---+---+---+  +---+---+---+---+
| 1 | 2 | 3 | C |  | 1 | 2 | 3 | 4 |
+---+---+---+---+  +---+---+---+---+
| 4 | 5 | 6 | D |  | Q | W | E | R |
+---+---+---+---+  +---+---+---+---+
| 7 | 8 | 9 | E |  | A | S | D | F |
+---+---+---+---+  +---+---+---+---+
| A | 0 | B | F |  | Z | X | C | V |
+---+---+---+---+  +---+---+---+---+
```

The proof cryptographically attests that you played the game exactly as recorded - useful for verifiable high scores, speedruns, or competitive gaming!

## Building

```bash
# Standard build (native execution + verification only)
cargo build --release

# With ZK proving support (requires nightly Rust)
cargo build --release --features stwo

# With interactive UI
cargo build --release --features ui

# Full build (UI + ZK proving)
cargo build --release --features "ui,stwo"

# Run tests
cargo test --features stwo
```

### Rust Toolchain

The STWO proving feature requires nightly Rust with specific unstable features (`portable_simd`). The project includes a `rust-toolchain.toml` that automatically selects the correct nightly version (`nightly-2025-07-14`) when building with the `stwo` feature.

If you don't have this nightly installed, rustup will install it automatically on first build.

### Feature Flags

| Feature | Description |
|---------|-------------|
| `stwo` | Enable ZK proving with STWO (requires nightly) |
| `ui` | Enable interactive play mode with minifb |
| `parallel` | Enable parallel proving (multi-threaded) |

## Architecture

The project is organized into five main modules:

| Module | Purpose |
|--------|---------|
| `chip8` | CHIP-8/SUPER-CHIP/XO-CHIP interpreter (CPU, memory, display, RNG) |
| `trace` | Execution trace generation with witness capture and input recording |
| `verify` | Native trace verification (deterministic replay) |
| `prover` | ZK proof generation and verification (STWO-based) |
| `ui` | Interactive gameplay with input recording |

### Prover Module Structure

```
src/prover/
├── mod.rs          # Module exports
├── types.rs        # Core types (M31, QM31, Claim, Proof)
├── columns.rs      # Trace column definitions (72 CPU, 8 memory, 7 display)
├── relations.rs    # LogUp lookup relations
├── trace_gen.rs    # Trace to columnar format conversion
├── interaction.rs  # LogUp interaction trace generation
├── components/     # AIR constraint definitions
│   ├── cpu/        # CPU execution constraints
│   ├── memory/     # Memory consistency constraints
│   └── display/    # Display update constraints
├── prove.rs        # Proof generation pipeline
└── verify.rs       # Proof verification
```

## How It Works

1. **Execution**: The CHIP-8 VM executes a ROM, recording witness data for each instruction
2. **Trace Generation**: Converts execution trace to columnar format with 72 CPU columns, memory table, and display table
3. **Proof Generation**: Creates STARK proof using Circle STARKs over the M31 field
4. **Verification**: Verifies proof without access to the full execution trace

### Trace Columns

The prover uses three AIR tables:

- **CPU Table** (72 columns): Clock, PC, registers V0-VF, I, SP, DT, ST, decoded opcode fields, instruction flags, memory/display operation counts
- **Memory Table** (9 columns): Address space, address, clock, value, is_write, multiplicity, prev_clk, prev_value, is_first_access
- **Display Table** (7 columns): Clock, x, y, prev_value, new_value, collision, multiplicity

### LogUp Protocol

Memory and display consistency is enforced using the LogUp permutation argument:
- CPU memory reads/writes must match entries in the sorted memory table
- Display pixel operations must match entries in the display table
- The sum of LogUp fractions must equal zero for a valid trace

### Implementation Status

The STWO integration follows the stark-v architectural pattern:

| Component | Status | Description |
|-----------|--------|-------------|
| Trace Generation | ✅ Complete | 72 CPU columns, 9 memory columns, 7 display columns |
| STARK Prover | ✅ Complete | Circle STARKs with FRI over M31 field |
| STARK Verifier | ✅ Complete | Full cryptographic verification via STWO verify() |
| ROM Commitment | ✅ Complete | Blake2s cryptographic hash |
| CPU Constraints | ✅ Complete | 42 constraints (decode, flags, PC transitions) |
| Memory Component | ✅ Complete | 4 constraints (boolean flags, read consistency) |
| Display Component | ✅ Complete | 5 constraints (boolean flags, XOR property) |
| Unified FrameworkEval | ✅ Complete | Multi-component constraints using stwo patterns |
| FrameworkComponent | ✅ Complete | All 3 components with TraceLocationAllocator |
| Multi-Component Proving | ✅ Complete | CPU, Memory, Display in single proof |
| Interaction Traces | ✅ Complete | LogUp fraction computation for memory/display |
| LogUp Integration | ✅ Complete | Sum verification enforced in verifier |
| XO-CHIP Support | ✅ Complete | 64KB memory, hi-res display, 2 planes |
| Interactive UI | ✅ Complete | Play games with keyboard, record inputs |

The implementation provides **full cryptographic security** for CHIP-8 execution:

- CPU instruction execution is fully proven (42 constraints)
- ROM integrity verified via Blake2s hash
- Memory/display consistency via LogUp (sum = 0 enforced)
- Proof tampering detected via STARK verification
- Interactive gameplay can be proven

## Benchmarking

The project includes a comprehensive benchmarking suite using Criterion with throughput metrics.

**How to run:**

```bash
# Full benchmark suite with HTML reports
cargo bench --features stwo

# Quick frequency report (stark-v style)
./scripts/bench_frequency.sh

# Specific benchmark
cargo bench --features stwo -- "proof_generation"
```

**Current Performance:**

| Metric | Value |
|--------|-------|
| Peak proving frequency | **~77 kHz** (optimized) |
| Typical proving frequency | **30-50 kHz** |
| Verification | < 1ms |

**Comparison context:**
- stark-v (RISC-V zkVM): 100+ kHz typical
- This is a dev implementation with CPU backend (not SIMD-optimized)
- The 42 constraints per row add overhead

The throughput varies with step count due to power-of-2 padding - you get best efficiency when steps match domain size (16, 32, 64, 128, 256...).

## Configuration

CHIP-8 has several implementation variants ("quirks"). Configure via `Chip8Config`:

| Flag | Default | Description |
|------|---------|-------------|
| `shift_uses_vy` | `false` | `8xy6`/`8xyE` shift Vy instead of Vx |
| `load_store_increments_i` | `true` | `Fx55`/`Fx65` increment I |
| `set_vf_on_i_overflow` | `false` | Set VF=1 on I overflow |
| `timer_tick_policy` | `Explicit` | Timer decrement mode |
| `xo_chip` | `false` | Enable XO-CHIP extensions |

### XO-CHIP Mode

Enable with `--xochip` flag or `Chip8Config::xo_chip()`:

- 64KB memory (vs 4KB standard)
- 128x64 hi-res display
- 2 display planes (4 colors)
- 16x16 sprites
- Scroll instructions (up, down, left, right)
- Long I register (16-bit addressing)
- Register range save/load

## Documentation

Detailed documentation is available in the `docs/` directory:

- [Architecture](docs/architecture.md) - System design and module organization
- [CHIP-8 Interpreter](docs/chip8-interpreter.md) - Instruction set and machine state
- [Trace Format](docs/trace-format.md) - Witness generation and structure
- [Verification](docs/verification.md) - Native trace replay
- [STWO Integration](docs/stwo-integration.md) - ZK proving details
- [Configuration](docs/configuration.md) - Quirk modes
- [API Reference](docs/api-reference.md) - Public types and functions
- [Implementation Insights](docs/IMPLEMENTATION_INSIGHTS.md) - Technical deep-dive

## References

- [STWO](https://github.com/starkware-libs/stwo) - Circle STARK proving system
- [stark-v](https://github.com/AntoineFONDEUR/stark-v) - RISC-V zkVM using STWO (architectural reference)
- [Circle STARKs Paper](https://eprint.iacr.org/2024/278)
- [CHIP-8 Technical Reference](http://devernay.free.fr/hacks/chip8/C8TECH10.HTM)
- [XO-CHIP Specification](https://johnearnest.github.io/Octo/docs/XO-ChipSpecification.html)

## License

MIT OR Apache-2.0
