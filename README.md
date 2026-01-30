# chip8-stwo-vm

A CHIP-8 virtual machine with zero-knowledge proof capabilities using the STWO proving system.

This project implements a complete zkVM for CHIP-8, allowing you to generate cryptographic proofs that a program executed correctly without revealing the execution trace. Play games interactively and prove your gameplay!

## Features

- **CHIP-8 Interpreter** - Complete implementation of all 35 CHIP-8 opcodes
- **SUPER-CHIP Support** - Hi-res mode (128x64), 16x16 sprites, scroll instructions
- **XO-CHIP Support** - 64KB memory, 2 display planes, additional instructions
- **WORMS-8 Game** - Turn-based artillery game with 320×200 256-color display, procedural terrain, physics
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
cargo run --features "ui,stwo" --release -- play roms/pong.ch8 --prove

# Play a game interactively and prove it
cargo run --release --features "ui,stwo" -- play roms/snake/snake.ch8 --prove

# Play XO-CHIP game (t8nks)
cargo run --release --features "ui,stwo" -- play roms/t8nks/t8nks.ch8 --xochip --prove

# Play WORMS-8 artillery game
cargo run --release --features ui -- play-worms8 --teams 2 --worms 2
```

## CLI Usage

```
chip8-stwo-vm - CHIP-8 VM with ZK proving capabilities

USAGE:
  chip8-stwo-vm run <rom.ch8> [OPTIONS]
  chip8-stwo-vm play <rom.ch8> [OPTIONS]
  chip8-stwo-vm play-worms8 [OPTIONS]

COMMANDS:
  run            Execute ROM non-interactively (no keyboard input)
  play           Play ROM interactively, then generate proof (requires --features ui)
  play-worms8    Play WORMS-8 artillery game (requires --features ui)

OPTIONS:
  --steps N      Execute N instructions (default: 1000 for run, unlimited for play)
  --seed S       RNG seed (default: 0xC0FFEE)
  --xochip       Enable XO-CHIP mode (64KB memory, hi-res display, etc.)
  --verify       Verify trace after execution (native verifier)
  --prove        Generate ZK proof (requires --features stwo)
  --proof FILE   Write proof to FILE (default: proof.bin)
  --speed N      CPU speed in Hz for play mode (default: 20000)
  --debug        Enable debug output (play mode only)

WORMS-8 OPTIONS:
  --teams N      Number of teams (2-4, default: 2)
  --worms N      Number of worms per team (1-4, default: 2)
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

## WORMS-8 Interactive Play

The `play-worms8` command launches an interactive turn-based artillery game built on an extended CHIP-8 VM. WORMS-8 features a 320×200 256-color display, procedural terrain, physics-based projectiles, and full ZK proof support.

### Quick Start

```bash
# Play WORMS-8 (default: 2 teams, 2 worms each)
cargo run --release --features ui -- play-worms8

# Custom team configuration
cargo run --release --features ui -- play-worms8 --teams 3 --worms 2

# With ZK proof generation
cargo run --release --features "ui,stwo" -- play-worms8 --teams 2 --worms 3 --prove
```

### Options

| Option | Default | Description |
|--------|---------|-------------|
| `--teams N` | 2 | Number of teams (2-4) |
| `--worms N` | 2 | Number of worms per team (1-4) |
| `--prove` | false | Generate ZK proof after game ends |
| `--proof FILE` | proof.bin | Output file for proof |

### Controls

| Key | Action |
|-----|--------|
| `←` / `→` | Adjust aim angle |
| `↑` / `↓` | Adjust power |
| `Space` | Fire weapon |
| `Enter` | End turn early |
| `Tab` / `Backspace` | Cycle through weapons |
| `ESC` | Exit game |

### Game Features

- **Turn-based gameplay** - Teams alternate turns with a fixed time limit
- **Procedural terrain** - Generated using Perlin noise with caves and varying materials
- **Wind system** - Affects projectile trajectories, changes each turn
- **Multiple weapons** - Bazooka, grenade, shotgun, airstrike, and more
- **Destructible terrain** - Explosions create craters and can cause worms to fall
- **Physics simulation** - Gravity, bounce, and collision detection
- **Camera tracking** - Follows active worm and projectiles
- **Health system** - Worms have HP that depletes from damage
- **Team colors** - Each team has a distinct color (red, blue, green, yellow)

### Architecture

WORMS-8 extends the standard CHIP-8 VM:

| Feature | CHIP-8 | WORMS-8 |
|---------|--------|---------|
| Display | 64×32 mono | 320×200 256-color |
| Memory | 4KB | 128KB |
| Colors | 1-bit | 8-bit palette |
| Input | 16-key hex | Arrow keys + actions |

The game state is fully deterministic, enabling replay and ZK proof generation for verifiable gameplay.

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
| `worms8` | WORMS-8 artillery game (extended VM, terrain, weapons, physics) |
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

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                         END-TO-END PROVING FLOW                              │
└──────────────────────────────────────────────────────────────────────────────┘

  ROM File              Keyboard Input (play mode)
     │                         │
     ▼                         ▼
┌─────────┐              ┌───────────┐
│  Load   │              │  Record   │
│  ROM    │              │  Inputs   │
└────┬────┘              └─────┬─────┘
     │                         │
     └──────────┬──────────────┘
                ▼
        ┌───────────────┐
        │   CHIP-8 VM   │    Execute instructions, capture witness data
        │   Execution   │    (memory reads/writes, display updates, RNG)
        └───────┬───────┘
                │
                ▼
        ┌───────────────┐
        │   Execution   │    Vec<TraceRow> with state snapshots
        │     Trace     │    and per-instruction witness
        └───────┬───────┘
                │
                ▼
        ┌───────────────┐
        │    Convert    │    Trace → Columnar tables (M31 field)
        │   to Tables   │    CPU (72 cols) + Memory (9 cols) + Display (7 cols)
        └───────┬───────┘
                │
                ▼
        ┌───────────────┐
        │     STWO      │    Circle STARKs over M31
        │    Prover     │    FRI-based polynomial commitment
        └───────┬───────┘
                │
                ▼
        ┌───────────────┐
        │  Chip8Proof   │    ~50-200 KB proof file
        │   (proof.bin) │    Proves execution without revealing trace
        └───────────────┘
                │
                ▼
        ┌───────────────┐
        │     STWO      │    Verify in <1s without the trace
        │   Verifier    │    Only needs: ROM + Proof
        └───────────────┘
                │
                ▼
           ✓ VALID or ✗ INVALID
```

**Key insight**: The proof is much smaller than the execution trace, and verification requires only the ROM and proof - not the full trace. This enables trustless verification of program execution.

## Architecture Overview

### CHIP-8 VM to Execution Trace

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                           CHIP-8 VIRTUAL MACHINE                            │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐         │
│  │      CPU        │    │     MEMORY      │    │    DISPLAY      │         │
│  │                 │    │                 │    │                 │         │
│  │  PC: 0x200      │    │  4KB/64KB RAM   │    │  64x32/128x64   │         │
│  │  V0-VF: regs    │◄──►│  ROM @ 0x200    │    │  2 planes       │         │
│  │  I: index       │    │  Stack @ 0x000  │    │  XOR drawing    │         │
│  │  SP: stack ptr  │    │                 │    │                 │         │
│  │  DT/ST: timers  │    └─────────────────┘    └─────────────────┘         │
│  │                 │            ▲                      ▲                   │
│  │  RNG state      │            │                      │                   │
│  └────────┬────────┘            │                      │                   │
│           │                     │                      │                   │
│           ▼                     │                      │                   │
│  ┌─────────────────────────────────────────────────────────────────┐       │
│  │                    INSTRUCTION FETCH & DECODE                    │       │
│  │                                                                  │       │
│  │   Fetch 2 bytes at PC  →  Decode opcode  →  Execute operation   │       │
│  │                                                                  │       │
│  │   Each step captures WITNESS DATA:                               │       │
│  │   • Memory reads/writes (addr, value, is_write)                  │       │
│  │   • Display updates (x, y, prev_pixel, new_pixel)                │       │
│  │   • RNG values used                                              │       │
│  │   • Key states read                                              │       │
│  └─────────────────────────────────────────────────────────────────┘       │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
                                      │
                                      ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                           EXECUTION TRACE                                   │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Vec<TraceRow> - One row per instruction executed:                         │
│                                                                             │
│   Step 0: { state_before, state_after, witness { mem_ops, display_ops } }   │
│   Step 1: { state_before, state_after, witness { mem_ops, display_ops } }   │
│   Step 2: { state_before, state_after, witness { mem_ops, display_ops } }   │
│   ...                                                                       │
│   Step N: { state_before, state_after, witness { mem_ops, display_ops } }   │
│                                                                             │
│   + final_state: Chip8State                                                 │
│   + config: Chip8Config                                                     │
│   + rom_hash: [u8; 32] (Blake2s)                                            │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Trace to STWO Columnar Format

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        TRACE GENERATION (trace_gen.rs)                      │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Execution Trace  ─────────────────────►  Columnar Trace Tables            │
│                                                                             │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                      CPU TABLE (72 columns)                         │   │
│   ├─────────────────────────────────────────────────────────────────────┤   │
│   │  clk  │ pc   │ v0-vf (16) │ i    │ sp  │ dt  │ st  │ opcode_hi/lo │   │
│   ├───────┼──────┼────────────┼──────┼─────┼─────┼─────┼──────────────┤   │
│   │   0   │ 0200 │ 00 00 ...  │ 0000 │  0  │  0  │  0  │   12 00      │   │
│   │   1   │ 0202 │ 00 00 ...  │ 0000 │  0  │  0  │  0  │   6A 05      │   │
│   │   2   │ 0204 │ 00 05 ...  │ 0000 │  0  │  0  │  0  │   D0 15      │   │
│   │  ...  │ ...  │    ...     │ ...  │ ... │ ... │ ... │    ...       │   │
│   └───────┴──────┴────────────┴──────┴─────┴─────┴─────┴──────────────┘   │
│                                                                             │
│   + Decoded fields: op_type, x_reg, y_reg, n_nibble, nn_byte, nnn_addr     │
│   + Flags: is_jump, is_call, is_ret, is_skip, is_draw, is_mem_op, etc.     │
│   + Operation counters: mem_read_count, mem_write_count, display_op_count  │
│                                                                             │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                    MEMORY TABLE (9 columns)                         │   │
│   ├─────────────────────────────────────────────────────────────────────┤   │
│   │ addr_space │ addr │ clk │ value │ is_write │ mult │ prev_clk │ ... │   │
│   ├────────────┼──────┼─────┼───────┼──────────┼──────┼──────────┼─────┤   │
│   │     0      │ 0200 │  0  │  0x12 │    0     │  1   │    0     │ ... │   │
│   │     0      │ 0201 │  0  │  0x00 │    0     │  1   │    0     │ ... │   │
│   │     0      │ 0202 │  1  │  0x6A │    0     │  1   │    0     │ ... │   │
│   │    ...     │ ...  │ ... │  ...  │   ...    │ ...  │   ...    │ ... │   │
│   └────────────┴──────┴─────┴───────┴──────────┴──────┴──────────┴─────┘   │
│                                                                             │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                   DISPLAY TABLE (7 columns)                         │   │
│   ├─────────────────────────────────────────────────────────────────────┤   │
│   │   clk   │   x   │   y   │ prev_val │ new_val │ collision │  mult   │   │
│   ├─────────┼───────┼───────┼──────────┼─────────┼───────────┼─────────┤   │
│   │    2    │   5   │  10   │    0     │    1    │     0     │    1    │   │
│   │    2    │   5   │  11   │    0     │    1    │     0     │    1    │   │
│   │   15    │   8   │   3   │    1     │    0    │     1     │    1    │   │
│   │   ...   │  ...  │  ...  │   ...    │   ...   │    ...    │   ...   │   │
│   └─────────┴───────┴───────┴──────────┴─────────┴───────────┴─────────┘   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### STWO Proving Pipeline

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                          STWO PROVING PIPELINE                              │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   COLUMNAR TRACES                                                           │
│        │                                                                    │
│        ▼                                                                    │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                    1. DOMAIN EXTENSION (M31 Field)                  │   │
│   │                                                                     │   │
│   │   • Pad traces to power-of-2 size                                   │   │
│   │   • Convert values to M31 field elements (prime p = 2^31 - 1)       │   │
│   │   • Extend to evaluation domain using Circle domain                 │   │
│   │                                                                     │   │
│   │   CPU:     [M31; 72 × 2^n]   (n = log2(padded_steps))              │   │
│   │   Memory:  [M31; 9 × 2^m]                                          │   │
│   │   Display: [M31; 7 × 2^k]                                          │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│        │                                                                    │
│        ▼                                                                    │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                    2. COMMITMENT SCHEME                             │   │
│   │                                                                     │   │
│   │   Tree 0: Preprocessed trace (empty for CHIP-8)                     │   │
│   │                  │                                                  │   │
│   │                  ▼                                                  │   │
│   │           ┌──────────────┐                                          │   │
│   │           │ Merkle Root  │◄──── Mixed into Fiat-Shamir channel      │   │
│   │           └──────────────┘                                          │   │
│   │                                                                     │   │
│   │   Tree 1: Main trace (CPU + Memory + Display)                       │   │
│   │                  │                                                  │   │
│   │                  ▼                                                  │   │
│   │           ┌──────────────┐                                          │   │
│   │           │ Merkle Root  │◄──── Mixed into channel                  │   │
│   │           └──────────────┘                                          │   │
│   │                                                                     │   │
│   │   Tree 2: Interaction trace (LogUp fractions)                       │   │
│   │                  │                                                  │   │
│   │                  ▼                                                  │   │
│   │           ┌──────────────┐                                          │   │
│   │           │ Merkle Root  │◄──── Mixed into channel                  │   │
│   │           └──────────────┘                                          │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│        │                                                                    │
│        ▼                                                                    │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                    3. AIR CONSTRAINT EVALUATION                     │   │
│   │                                                                     │   │
│   │   CPU Component (42 constraints):                                   │   │
│   │   ├── Opcode decode constraints (hi/lo byte decomposition)          │   │
│   │   ├── Flag validity (boolean constraints for instruction types)     │   │
│   │   ├── PC transition (jump/call/ret/skip/sequential)                 │   │
│   │   ├── Register update constraints                                   │   │
│   │   └── Timer decrement constraints                                   │   │
│   │                                                                     │   │
│   │   Memory Component (4 constraints):                                 │   │
│   │   ├── Boolean flags (is_write, is_first_access)                     │   │
│   │   ├── Read consistency (value matches previous write)               │   │
│   │   └── Clock ordering (monotonic within same address)                │   │
│   │                                                                     │   │
│   │   Display Component (5 constraints):                                │   │
│   │   ├── Boolean flags (prev_value, new_value ∈ {0,1})                 │   │
│   │   ├── XOR property: new = prev XOR sprite_bit                       │   │
│   │   └── Collision detection: collision = (prev=1 ∧ sprite_bit=1)      │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│        │                                                                    │
│        ▼                                                                    │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                    4. LOGUP PERMUTATION ARGUMENT                    │   │
│   │                                                                     │   │
│   │   Memory consistency via LogUp:                                     │   │
│   │                                                                     │   │
│   │   CPU side (consumer):     -1 / combine(rel, [addr, clk, val, rw])  │   │
│   │   Memory side (producer):  +1 / combine(rel, [addr, clk, val, rw])  │   │
│   │                                                                     │   │
│   │   ∑ (all fractions) = 0  ⟺  Memory accesses are consistent          │   │
│   │                                                                     │   │
│   │   Display consistency via LogUp:                                    │   │
│   │                                                                     │   │
│   │   CPU side:     -1 / combine(rel, [clk, x, y, prev, new])           │   │
│   │   Display side: +1 / combine(rel, [clk, x, y, prev, new])           │   │
│   │                                                                     │   │
│   │   ∑ (all fractions) = 0  ⟺  Display operations are consistent       │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│        │                                                                    │
│        ▼                                                                    │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                    5. FRI PROTOCOL (STARK Proof)                    │   │
│   │                                                                     │   │
│   │   Constraint polynomial composition:                                │   │
│   │                                                                     │   │
│   │      C(x) = ∑ αᵢ · constraintᵢ(x) / Zₕ(x)                          │   │
│   │                                                                     │   │
│   │   FRI commitment phases:                                            │   │
│   │                                                                     │   │
│   │      ┌─────────────┐     ┌─────────────┐           ┌─────────────┐  │   │
│   │      │  Round 0    │────►│  Round 1    │───► ... ──│  Round k    │  │   │
│   │      │  (fold)     │     │  (fold)     │           │  (constant) │  │   │
│   │      └─────────────┘     └─────────────┘           └─────────────┘  │   │
│   │                                                                     │   │
│   │   Query phase:                                                      │   │
│   │   • Random query points from Fiat-Shamir                            │   │
│   │   • Open Merkle paths at query positions                            │   │
│   │   • Verify consistency between rounds                               │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│        │                                                                    │
│        ▼                                                                    │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                    6. FINAL PROOF                                   │   │
│   │                                                                     │   │
│   │   Chip8Proof {                                                      │   │
│   │       public_data: {                                                │   │
│   │           initial_state,    // PC=0x200, registers zeroed           │   │
│   │           final_state,      // Ending VM state                      │   │
│   │           rom_hash,         // Blake2s(ROM bytes)                   │   │
│   │           step_count,       // Number of instructions               │   │
│   │       },                                                            │   │
│   │       claim: {                                                      │   │
│   │           cpu_log_size,     // log2(CPU table rows)                 │   │
│   │           memory_log_size,  // log2(Memory table rows)              │   │
│   │           display_log_size, // log2(Display table rows)             │   │
│   │       },                                                            │   │
│   │       interaction_claim: {                                          │   │
│   │           claimed_sum,      // Should be 0 for valid trace          │   │
│   │       },                                                            │   │
│   │       stark_proof_bytes,    // Serialized FRI proof                 │   │
│   │       pow_nonce,            // Proof of work nonce                  │   │
│   │   }                                                                 │   │
│   │                                                                     │   │
│   │   Typical size: ~50-200 KB depending on step count                  │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Verification Flow

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                          VERIFICATION FLOW                                  │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   INPUTS:                                                                   │
│   ├── Proof (Chip8Proof)                                                    │
│   └── ROM bytes                                                             │
│                                                                             │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  Step 1: ROM COMMITMENT CHECK                                       │   │
│   │                                                                     │   │
│   │  Blake2s(ROM) == proof.public_data.rom_hash ?                       │   │
│   │                                                                     │   │
│   │  ✓ Pass: ROM matches claimed hash                                   │   │
│   │  ✗ Fail: ROM was tampered or wrong ROM provided                     │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                          │                                                  │
│                          ▼                                                  │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  Step 2: REPLAY FIAT-SHAMIR CHANNEL                                 │   │
│   │                                                                     │   │
│   │  • Initialize Blake2s channel                                       │   │
│   │  • Mix in public_data                                               │   │
│   │  • Read commitments from proof                                      │   │
│   │  • Derive same random challenges as prover                          │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                          │                                                  │
│                          ▼                                                  │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  Step 3: PROOF OF WORK CHECK                                        │   │
│   │                                                                     │   │
│   │  Verify pow_nonce satisfies difficulty requirement                  │   │
│   │  (Prevents grinding attacks on Fiat-Shamir)                         │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                          │                                                  │
│                          ▼                                                  │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  Step 4: LOGUP SUM CHECK                                            │   │
│   │                                                                     │   │
│   │  interaction_claim.total_sum == 0 ?                                 │   │
│   │                                                                     │   │
│   │  ✓ Pass: Memory and display operations are consistent               │   │
│   │  ✗ Fail: Fabricated memory reads or invalid display updates         │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                          │                                                  │
│                          ▼                                                  │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  Step 5: STARK VERIFICATION (stwo::verify)                          │   │
│   │                                                                     │   │
│   │  • Verify Merkle commitments                                        │   │
│   │  • Check FRI folding consistency                                    │   │
│   │  • Verify query responses                                           │   │
│   │  • Check constraint evaluations at query points                     │   │
│   │                                                                     │   │
│   │  ✓ Pass: Execution trace satisfies all AIR constraints              │   │
│   │  ✗ Fail: Constraint violation detected                              │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                          │                                                  │
│                          ▼                                                  │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                       VERIFICATION RESULT                           │   │
│   │                                                                     │   │
│   │  ✓ VALID: The claimed execution of ROM with given inputs            │   │
│   │           produced the stated final state, without revealing        │   │
│   │           the full execution trace.                                 │   │
│   │                                                                     │   │
│   │  What this proves:                                                  │   │
│   │  • The exact ROM was executed (Blake2s commitment)                  │   │
│   │  • Each instruction followed CHIP-8 semantics (CPU constraints)     │   │
│   │  • Memory reads returned previously written values (LogUp)          │   │
│   │  • Display operations XOR'd pixels correctly (Display constraints)  │   │
│   │  • The final state is the authentic result of execution             │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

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

### CHIP-8 Behaviors

**Wait for Key (Fx0A):** Implements COSMAC VIP behavior - waits for a key to be pressed AND released before continuing. This prevents accidental double-inputs when selecting menu items at high CPU speeds.

**Display Clearing:** The `00FF` (hi-res) and `00FE` (lo-res) instructions always clear the display, even when the mode doesn't change. Many games rely on this behavior.

**XOR Drawing:** Sprites are drawn using XOR, which can cause flicker at low speeds. The default CPU speed of 20000 Hz minimizes visible flicker.

**Timer Ticks:** Delay (DT) and Sound (ST) timers decrement at 60 Hz, independent of CPU instruction rate.

## Sample Output

```
$ cargo run --release --features stwo -- run roms/demo.ch8 --steps 1000 --prove

Executed 1000 steps in 0.02s (50.00 kHz trace generation)
Final PC: 0x0234
Final registers: [0, 5, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]

Generating ZK proof...
Proof generated:
  - CPU trace log size: 10
  - Memory trace log size: 12
  - Display trace log size: 8
  - Proof size: 89424 bytes
  - Proving time: 0.312s
  - Proving speed: 3.21 kHz (3205 steps/sec)
ZK proof verification: OK (0.045s)
Proof written to: proof.bin (89512 bytes)
```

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
