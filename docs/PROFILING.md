# Stwo Prover Profiling Guide

This guide explains how to profile the WORMS-8 prover to understand where time is spent during proof generation.

## Quick Start

```bash
# 1. Play a game and dump the execution trace
cargo run --features "ui,stwo" --release -- play-worms8 --dump-trace game.trace

# 2. Profile proving with tracing output
RUST_LOG=info cargo run --features stwo --release -- \
    worms8 roms/test.w8 --steps 1000 --prove --profile

# 3. Or run benchmarks on the dumped trace
cargo bench --features stwo -- game_trace
```

## Profiling Methods

### 1. Tracing Output (Quick Inspection)

Enable structured logging to see timing per phase:

```bash
# Basic info-level tracing
RUST_LOG=info cargo run --features stwo --release -- \
    worms8 test.w8 --steps 1000 --prove --profile

# Debug-level for more detail
RUST_LOG=debug cargo run --features stwo --release -- \
    worms8 test.w8 --steps 500 --prove --profile
```

**Sample output:**
```
Profiling enabled: tracing output to stderr (set RUST_LOG for verbosity)
INFO prove_execution{steps=1000}: Starting proof generation for 1000 steps
INFO prove_execution{steps=1000}:generate_traces: Generating columnar traces from 1000 steps
INFO prove_execution{steps=1000}: Trace sizes computed cpu_log_size=10 memory_log_size=12 ...
INFO prove_execution{steps=1000}:precompute_twiddles{log_size=12}: ...
INFO prove_execution{steps=1000}:commit_main_trace: ...
INFO prove_execution{steps=1000}:proof_of_work{pow_bits=20}: ...
INFO prove_execution{steps=1000}:generate_interaction_trace: Generating LogUp interaction traces
INFO prove_execution{steps=1000}:fri_proving: ...
INFO prove_execution{steps=1000}: Proof generation complete proof_size=123456
```

### 2. Chrome Trace Format (Visual Timeline)

Generate a trace file for Chrome's built-in trace viewer:

```bash
RUST_LOG=info WORMS8_CHROME_TRACE=1 cargo run --features stwo --release -- \
    worms8 test.w8 --steps 1000 --prove --profile
```

Then:
1. Open Chrome browser
2. Navigate to `chrome://tracing`
3. Click "Load" and select `worms8_trace.json`
4. Use WASD to navigate, mouse to zoom

The Chrome trace shows:
- Hierarchical view of proving phases
- Exact timing for each span
- Parallel execution (if enabled)
- Thread activity

### 3. Flamegraph (CPU Profiling)

For deep profiling of where CPU time is spent:

```bash
# Install flamegraph tool
cargo install flamegraph

# Generate flamegraph (macOS requires sudo for dtrace)
sudo cargo flamegraph --features stwo --release --bin chip8-stwo-vm -- \
    worms8 test.w8 --steps 500 --prove

# View the result
open flamegraph.svg
```

The flamegraph shows:
- Full call stack with time spent
- Hot functions in the Stwo library
- Memory allocation patterns
- I/O bottlenecks

### 4. Benchmarking with Criterion

For reproducible measurements:

```bash
# Run all prover benchmarks
cargo bench --features stwo

# Run only game trace benchmarks
cargo bench --features stwo -- game_trace

# Run with specific sample size
cargo bench --features stwo -- --sample-size 20 worms8_proving
```

Benchmark reports are saved to `target/criterion/`.

## Working with Game Traces

### Dumping a Trace

Play a game and save the execution trace:

```bash
# Interactive game with trace dump
cargo run --features "ui,stwo" --release -- \
    play-worms8 --teams 2 --worms 3 --dump-trace my_game.trace

# The trace contains:
# - Every step's CPU state
# - Memory, display, terrain operations
# - Turn numbers for epoch filtering
# - RNG calls for determinism
```

### Analyzing Trace Complexity

Before proving, check the trace complexity:

```rust
use chip8_stwo_vm::worms8::trace::{Trace, ComplexityMetrics};

let trace_bytes = std::fs::read("game.trace").unwrap();
let trace: Trace = bincode::deserialize(&trace_bytes).unwrap();

let metrics = trace.complexity_metrics();
metrics.print_summary();

// Output:
// Trace Complexity Metrics:
//   Steps: 4523
//   Log sizes: cpu=13, mem=15, disp=12, terr=8
//   Operations: mem=28340, disp=1523, terr=89
//   Total columns: 138
//   Unique turns: 42
//   Est. proof size: 245760 bytes
```

### Proving a Dumped Trace

Currently, the CLI doesn't have a direct "prove trace file" command. Here's how to do it programmatically:

```rust
use chip8_stwo_vm::worms8::trace::Trace;
use chip8_stwo_vm::prover::worms8::{prove_execution, verify_proof};

// Load the trace
let trace_bytes = std::fs::read("game.trace").unwrap();
let trace: Trace = bincode::deserialize(&trace_bytes).unwrap();

// The ROM is empty for synthetic traces (game logic not in ROM)
let rom: Vec<u8> = vec![];

// Generate and verify proof
let proof = prove_execution(&trace, &rom).expect("proving failed");
verify_proof(&proof, &rom).expect("verification failed");

// Save proof
let proof_bytes = bincode::serialize(&proof).unwrap();
std::fs::write("game.proof", proof_bytes).unwrap();
```

### Adding CLI Support for Trace Files

To add a `prove-trace` command to the CLI, add to `main.rs`:

```rust
"prove-trace" => {
    let trace_path = args.next().expect("trace path required");
    let trace_bytes = std::fs::read(&trace_path).expect("failed to read trace");
    let trace: Worms8Trace = bincode::deserialize(&trace_bytes).expect("invalid trace");

    println!("Loaded trace: {} steps", trace.steps.len());
    trace.complexity_metrics().print_summary();

    if do_prove {
        generate_and_verify_worms8_proof(&trace, &[], proof_path);
    }
}
```

## Expected Timing Breakdown

For a typical game session (4000+ frames):

| Phase | Expected % | Description |
|-------|-----------|-------------|
| Trace Generation | 5-15% | VM state → columnar format |
| Twiddle Precompute | 2-5% | FFT preparation |
| Commitment (Tree 1) | 20-30% | Merkle tree of main trace |
| LogUp Generation | 15-25% | Interaction trace computation |
| Commitment (Tree 2) | 10-15% | Merkle tree of interaction |
| FRI Proving | 25-40% | Polynomial commitment protocol |
| Proof of Work | 1-5% | Grinding (POW_BITS dependent) |

## Optimization Tips

Based on profiling results:

### If Trace Generation is Slow
- Stream trace generation instead of building full array
- Pre-allocate column vectors
- Use parallel iteration for independent columns

### If LogUp is Slow
- Batch more aggressively
- Use rayon for parallel relation evaluation
- Consider splitting large tables

### If FRI is Slow
- Enable `parallel` feature: `cargo build --features "stwo,parallel"`
- Tune log sizes (smaller traces = faster FRI)
- Consider epoch-based proving for large traces

### If Commitment is Slow
- Enable parallel Merkle tree construction
- Profile memory allocation patterns
- Consider streaming commitment

## Profiled Spans Reference

The following tracing spans are instrumented:

### prove.rs
- `prove_execution` - Main entry, fields: `steps`
- `prove_epoch` - Epoch proving, fields: `epoch_id`, `turns`

### Nested spans within proving:
- `generate_traces` - VM state to columns
- `precompute_twiddles` - FFT setup, fields: `log_size`
- `convert_to_circle_evals` - Column conversion
- `commit_main_trace` - Tree 1 commitment
- `proof_of_work` - PoW grinding, fields: `pow_bits`
- `generate_interaction_trace` - LogUp generation
- `commit_interaction_trace` - Tree 2 commitment
- `fri_proving` - FRI protocol

### trace_gen.rs
- `generate_traces` - Main function, fields: `steps`
- `fill_cpu_rows` - CPU column population, fields: `count`
- `sort_memory_accesses` - Memory sorting, fields: `count`
- `generate_epoch_traces` - Epoch filtering, fields: `epoch_id`, `start_turn`, `end_turn`

### interaction.rs
- `generate_interaction_trace` - Main function
- `memory_interaction` - Memory table LogUp
- `display_interaction` - Display table LogUp
- `terrain_interaction` - Terrain table LogUp

## Environment Variables

| Variable | Description |
|----------|-------------|
| `RUST_LOG` | Log level filter (error/warn/info/debug/trace) |
| `WORMS8_CHROME_TRACE` | If set, outputs Chrome trace to `worms8_trace.json` |

## Files Generated

| File | Description |
|------|-------------|
| `game.trace` | Bincode-serialized execution trace |
| `proof.bin` | Bincode-serialized STARK proof |
| `worms8_trace.json` | Chrome trace format (when WORMS8_CHROME_TRACE set) |
| `flamegraph.svg` | CPU flamegraph (when using cargo-flamegraph) |
| `target/criterion/` | Benchmark results and history |
