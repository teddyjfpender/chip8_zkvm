//! Benchmarks for CHIP-8 STWO prover.
//!
//! Run with: cargo bench --features stwo
//!
//! Metrics reported:
//! - Time per iteration
//! - Throughput in steps/second (proving frequency)
//!
//! The proving frequency (kHz) indicates how many VM steps can be proven per second.
//! Higher is better. For reference:
//! - 1 kHz = 1,000 steps/second
//! - 1 MHz = 1,000,000 steps/second

#![cfg(feature = "stwo")]

use criterion::{
    black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput,
};
use std::time::{Duration, Instant};

use chip8_stwo_vm::chip8::{Chip8, Chip8Config};
use chip8_stwo_vm::prover::{prove_execution, verify_proof};
use chip8_stwo_vm::trace::Trace;

/// Simple ROM that loads a value and jumps (2 instructions looping).
fn simple_loop_rom() -> Vec<u8> {
    vec![
        0x60, 0x05, // LD V0, 5
        0x12, 0x00, // JP 0x200
    ]
}

/// ROM with arithmetic operations.
fn arithmetic_rom() -> Vec<u8> {
    vec![
        0x60, 0x01, // LD V0, 1
        0x61, 0x02, // LD V1, 2
        0x70, 0x03, // ADD V0, 3
        0x80, 0x14, // ADD V0, V1
        0x12, 0x00, // JP 0x200
    ]
}

/// ROM with more complex instruction mix.
fn mixed_instructions_rom() -> Vec<u8> {
    vec![
        0x60, 0x0A, // LD V0, 10
        0x61, 0x05, // LD V1, 5
        0x62, 0x03, // LD V2, 3
        0x80, 0x12, // AND V0, V1
        0x80, 0x23, // XOR V0, V2
        0x70, 0x01, // ADD V0, 1
        0x30, 0x00, // SE V0, 0
        0x12, 0x00, // JP 0x200
    ]
}

fn setup_vm_and_trace(rom: &[u8], steps: usize) -> Trace {
    let cfg = Chip8Config::default();
    let mut vm = Chip8::with_seed(cfg, 12345);
    vm.load_rom(rom);
    Trace::generate(&mut vm, steps, 12345).unwrap()
}

// ============================================
// Trace Generation Benchmarks
// ============================================

fn bench_trace_generation(c: &mut Criterion) {
    let rom = simple_loop_rom();
    let cfg = Chip8Config::default();

    let mut group = c.benchmark_group("trace_generation");

    for steps in [16, 64, 256, 1024] {
        group.throughput(Throughput::Elements(steps as u64));
        group.bench_with_input(BenchmarkId::from_parameter(steps), &steps, |b, &steps| {
            b.iter(|| {
                let mut vm = Chip8::with_seed(cfg.clone(), 12345);
                vm.load_rom(&rom);
                black_box(Trace::generate(&mut vm, steps, 12345).unwrap())
            });
        });
    }

    group.finish();
}

// ============================================
// Proof Generation Benchmarks (with throughput)
// ============================================

fn bench_proof_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("proof_generation");

    // Simple ROM at different step counts
    let simple_rom = simple_loop_rom();
    for steps in [4, 8, 16, 32, 64] {
        let trace = setup_vm_and_trace(&simple_rom, steps);
        let rom = simple_rom.clone();

        // Set throughput to measure steps/second (proving frequency)
        group.throughput(Throughput::Elements(steps as u64));

        group.bench_with_input(
            BenchmarkId::new("simple", steps),
            &(trace, rom),
            |b, (trace, rom)| {
                b.iter(|| black_box(prove_execution(trace, rom).unwrap()));
            },
        );
    }

    // Different ROMs at 16 steps
    let steps = 16u64;
    group.throughput(Throughput::Elements(steps));

    let arithmetic = arithmetic_rom();
    let trace = setup_vm_and_trace(&arithmetic, steps as usize);
    group.bench_with_input(
        BenchmarkId::new("arithmetic", steps),
        &(trace, arithmetic),
        |b, (trace, rom)| {
            b.iter(|| black_box(prove_execution(trace, rom).unwrap()));
        },
    );

    let mixed = mixed_instructions_rom();
    let trace = setup_vm_and_trace(&mixed, steps as usize);
    group.bench_with_input(
        BenchmarkId::new("mixed", steps),
        &(trace, mixed),
        |b, (trace, rom)| {
            b.iter(|| black_box(prove_execution(trace, rom).unwrap()));
        },
    );

    group.finish();
}

// ============================================
// Verification Benchmarks
// ============================================

fn bench_verification(c: &mut Criterion) {
    let mut group = c.benchmark_group("verification");

    let rom = simple_loop_rom();
    for steps in [4, 16, 64] {
        let trace = setup_vm_and_trace(&rom, steps);
        let proof = prove_execution(&trace, &rom).unwrap();
        let rom_clone = rom.clone();

        group.throughput(Throughput::Elements(steps as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(steps),
            &(proof, rom_clone),
            |b, (proof, rom)| {
                b.iter(|| black_box(verify_proof(proof, rom).unwrap()));
            },
        );
    }

    group.finish();
}

// ============================================
// End-to-End Benchmarks
// ============================================

fn bench_e2e(c: &mut Criterion) {
    let rom = simple_loop_rom();
    let cfg = Chip8Config::default();

    let mut group = c.benchmark_group("e2e");

    for steps in [8, 16, 32] {
        group.throughput(Throughput::Elements(steps as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(steps),
            &steps,
            |b, &steps| {
                b.iter(|| {
                    let mut vm = Chip8::with_seed(cfg.clone(), 12345);
                    vm.load_rom(&rom);
                    let trace = Trace::generate(&mut vm, steps, 12345).unwrap();
                    let proof = prove_execution(&trace, &rom).unwrap();
                    black_box(verify_proof(&proof, &rom).unwrap())
                });
            },
        );
    }

    group.finish();
}

// ============================================
// Proving Frequency Report (stark-v style)
// ============================================

/// Standalone benchmark that prints proving frequency in kHz like stark-v.
/// Run with: cargo bench --features stwo -- "proving_frequency"
fn bench_proving_frequency(c: &mut Criterion) {
    let rom = simple_loop_rom();

    println!("\n========================================");
    println!("CHIP-8 STWO Prover - Frequency Benchmark");
    println!("========================================\n");

    for steps in [16, 32, 64, 128, 256] {
        let trace = setup_vm_and_trace(&rom, steps);

        // Warmup
        let _ = prove_execution(&trace, &rom).unwrap();

        // Measure multiple iterations
        let iterations = 5;
        let mut total_duration = Duration::ZERO;

        for _ in 0..iterations {
            let start = Instant::now();
            let _ = prove_execution(&trace, &rom).unwrap();
            total_duration += start.elapsed();
        }

        let avg_secs = total_duration.as_secs_f64() / iterations as f64;
        let prove_hz = (steps as f64 / avg_secs).ceil() as u64;
        let prove_khz = prove_hz as f64 / 1_000.0;

        println!(
            "  {steps:>4} steps:  {prove_khz:>8.3} kHz  ({avg_secs:.4}s)",
        );
    }

    println!("\n========================================\n");

    // Also register as a criterion benchmark for tracking
    c.bench_function("proving_frequency_report", |b| {
        let trace = setup_vm_and_trace(&rom, 64);
        b.iter(|| black_box(prove_execution(&trace, &rom).unwrap()));
    });
}

// ============================================
// WORMS-8 Benchmarks
// ============================================

use chip8_stwo_vm::worms8::vm::Worms8;
use chip8_stwo_vm::worms8::trace::{Trace as Worms8Trace, StepWitness};
use chip8_stwo_vm::worms8::asm::Epoch;
use chip8_stwo_vm::prover::worms8::{
    prove::prove_execution as worms8_prove,
    prove::prove_epoch,
    verify::verify_proof as worms8_verify,
    EpochProof,
};

/// Simple WORMS-8 ROM: LD V0, 5; JP 0x200
fn worms8_simple_rom() -> Vec<u8> {
    vec![
        0x60, 0x05, // LD V0, 5
        0x12, 0x00, // JP 0x200
    ]
}

/// WORMS-8 ROM with arithmetic (uses standard CHIP-8 ops)
fn worms8_arithmetic_rom() -> Vec<u8> {
    vec![
        0x60, 0x01, // LD V0, 1
        0x61, 0x02, // LD V1, 2
        0x70, 0x03, // ADD V0, 3
        0x80, 0x14, // ADD V0, V1
        0x12, 0x00, // JP 0x200
    ]
}

/// Generate WORMS-8 trace for benchmarking
fn setup_worms8_trace(rom: &[u8], steps: usize) -> Worms8Trace {
    use blake2::{Blake2s256, Digest};

    let mut vm = Worms8::with_seed(12345);
    vm.load_rom(rom);

    let mut hasher = Blake2s256::new();
    hasher.update(rom);
    let rom_hash: [u8; 32] = hasher.finalize().into();

    let initial_state = vm.state.clone();
    let mut trace = Worms8Trace::new(12345, rom_hash, initial_state);

    for step_num in 0..steps {
        let state_before = vm.state.clone();
        let pc = vm.state.pc;
        let hi = vm.mem.read_u8(pc);
        let lo = vm.mem.read_u8(pc + 1);
        let opcode = ((hi as u16) << 8) | (lo as u16);

        if opcode == 0x0000 {
            break;
        }

        let mut witness = StepWitness::with_state(step_num as u64, state_before);
        witness.opcode = opcode;

        if vm.step(false).is_err() {
            break;
        }

        trace.add_step(witness, vm.state.clone());
    }

    trace.finalize(vm.state.clone(), trace.steps.len() as u64, None);
    trace
}

fn bench_worms8_proof_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("worms8_proof_generation");

    let simple_rom = worms8_simple_rom();
    for steps in [4, 8, 16, 32] {
        let trace = setup_worms8_trace(&simple_rom, steps);
        let rom = simple_rom.clone();

        group.throughput(Throughput::Elements(steps as u64));
        group.bench_with_input(
            BenchmarkId::new("simple", steps),
            &(trace, rom),
            |b, (trace, rom)| {
                b.iter(|| black_box(worms8_prove(trace, rom).unwrap()));
            },
        );
    }

    group.finish();
}

fn bench_worms8_verification(c: &mut Criterion) {
    let mut group = c.benchmark_group("worms8_verification");

    let rom = worms8_simple_rom();
    for steps in [4, 16] {
        let trace = setup_worms8_trace(&rom, steps);
        let proof = worms8_prove(&trace, &rom).unwrap();
        let rom_clone = rom.clone();

        group.throughput(Throughput::Elements(steps as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(steps),
            &(proof, rom_clone),
            |b, (proof, rom)| {
                b.iter(|| black_box(worms8_verify(proof, rom).unwrap()));
            },
        );
    }

    group.finish();
}

/// WORMS-8 proving frequency benchmark
fn bench_worms8_proving_frequency(c: &mut Criterion) {
    let rom = worms8_simple_rom();

    println!("\n========================================");
    println!("WORMS-8 STWO Prover - Frequency Benchmark");
    println!("========================================\n");

    for steps in [16, 32, 64, 128] {
        let trace = setup_worms8_trace(&rom, steps);

        // Warmup
        let _ = worms8_prove(&trace, &rom).unwrap();

        // Measure multiple iterations
        let iterations = 5;
        let mut total_duration = Duration::ZERO;

        for _ in 0..iterations {
            let start = Instant::now();
            let _ = worms8_prove(&trace, &rom).unwrap();
            total_duration += start.elapsed();
        }

        let avg_secs = total_duration.as_secs_f64() / iterations as f64;
        let prove_hz = (steps as f64 / avg_secs).ceil() as u64;
        let prove_khz = prove_hz as f64 / 1_000.0;

        println!(
            "  {steps:>4} steps:  {prove_khz:>8.3} kHz  ({avg_secs:.4}s)",
        );
    }

    println!("\n========================================\n");

    // Register as criterion benchmark
    c.bench_function("worms8_proving_frequency_report", |b| {
        let trace = setup_worms8_trace(&rom, 64);
        b.iter(|| black_box(worms8_prove(&trace, &rom).unwrap()));
    });
}

// ============================================
// WORMS-8 Epoch Proving Benchmarks
// ============================================

/// Generate WORMS-8 trace with turn numbers for epoch proving
fn setup_worms8_trace_with_turns(rom: &[u8], steps: usize, turns: u32) -> Worms8Trace {
    use blake2::{Blake2s256, Digest};

    let mut vm = Worms8::with_seed(12345);
    vm.load_rom(rom);

    let mut hasher = Blake2s256::new();
    hasher.update(rom);
    let rom_hash: [u8; 32] = hasher.finalize().into();

    let initial_state = vm.state.clone();
    let mut trace = Worms8Trace::new(12345, rom_hash, initial_state);

    let steps_per_turn = if turns > 0 { steps / turns as usize } else { steps };
    let mut current_turn = 0u32;

    for step_num in 0..steps {
        let state_before = vm.state.clone();
        let pc = vm.state.pc;
        let hi = vm.mem.read_u8(pc);
        let lo = vm.mem.read_u8(pc + 1);
        let opcode = ((hi as u16) << 8) | (lo as u16);

        if opcode == 0x0000 {
            break;
        }

        let mut witness = StepWitness::with_turn(step_num as u64, state_before, current_turn);
        witness.opcode = opcode;

        if vm.step(false).is_err() {
            break;
        }

        trace.add_step(witness, vm.state.clone());

        // Advance turn
        if steps_per_turn > 0 && (step_num + 1) % steps_per_turn == 0 && current_turn < turns - 1 {
            current_turn += 1;
        }
    }

    trace.finalize(vm.state.clone(), trace.steps.len() as u64, None);
    trace
}

/// Compute state hash for benchmarking
#[allow(dead_code)]
fn compute_state_hash(vm: &Worms8) -> [u8; 32] {
    use blake2::{Blake2s256, Digest};
    let mut hasher = Blake2s256::new();
    hasher.update(&vm.state.pc.to_le_bytes());
    hasher.update(&vm.state.v);
    hasher.update(&vm.state.acc.to_le_bytes());
    hasher.finalize().into()
}

fn bench_worms8_epoch_proving(c: &mut Criterion) {
    let mut group = c.benchmark_group("worms8_epoch_proving");

    let rom = worms8_arithmetic_rom();

    // Single epoch proving
    for steps in [16, 32, 64] {
        let trace = setup_worms8_trace_with_turns(&rom, steps, 1);
        let state_hash = [0u8; 32]; // Simplified for benchmark

        let epoch = Epoch {
            epoch_id: 0,
            start_state_hash: state_hash,
            end_state_hash: state_hash,
            input_commitment: [0u8; 32],
            instruction_count: steps as u64,
            turn_count: 1,
            prev_proof_hash: [0u8; 32],
            start_turn: 0,
            end_turn: 1,
        };

        group.throughput(Throughput::Elements(steps as u64));
        group.bench_with_input(
            BenchmarkId::new("single_epoch", steps),
            &(trace, rom.clone(), epoch),
            |b, (trace, rom, epoch)| {
                b.iter(|| black_box(prove_epoch(trace, rom, epoch).unwrap()));
            },
        );
    }

    group.finish();
}

fn bench_worms8_epoch_chain_proving(c: &mut Criterion) {
    let mut group = c.benchmark_group("worms8_epoch_chain");

    let rom = worms8_arithmetic_rom();
    let steps = 64;
    let epochs_count = 3;

    // Generate trace with multiple turns
    let trace = setup_worms8_trace_with_turns(&rom, steps, epochs_count);

    // Measure proving a chain of epochs
    group.throughput(Throughput::Elements(steps as u64));
    group.bench_function(
        BenchmarkId::new("chain", format!("{}_epochs", epochs_count)),
        |b| {
            b.iter(|| {
                let mut proofs: Vec<EpochProof> = Vec::new();
                let state_hash = [0u8; 32];

                for epoch_id in 0..epochs_count {
                    let prev_hash = if epoch_id == 0 {
                        [0u8; 32]
                    } else {
                        proofs.last().unwrap().proof_hash()
                    };

                    let epoch = Epoch {
                        epoch_id,
                        start_state_hash: state_hash,
                        end_state_hash: state_hash,
                        input_commitment: [0u8; 32],
                        instruction_count: 0,
                        turn_count: 1,
                        prev_proof_hash: prev_hash,
                        start_turn: epoch_id,
                        end_turn: epoch_id + 1,
                    };

                    let proof = prove_epoch(&trace, &rom, &epoch).unwrap();
                    proofs.push(proof);
                }

                black_box(proofs)
            });
        },
    );

    group.finish();
}

/// Epoch proving frequency benchmark
fn bench_worms8_epoch_frequency(c: &mut Criterion) {
    let rom = worms8_arithmetic_rom();

    println!("\n========================================");
    println!("WORMS-8 Epoch Prover - Frequency Benchmark");
    println!("========================================\n");

    for steps in [16, 32, 64, 128] {
        let trace = setup_worms8_trace_with_turns(&rom, steps, 1);
        let state_hash = [0u8; 32];

        let epoch = Epoch {
            epoch_id: 0,
            start_state_hash: state_hash,
            end_state_hash: state_hash,
            input_commitment: [0u8; 32],
            instruction_count: steps as u64,
            turn_count: 1,
            prev_proof_hash: [0u8; 32],
            start_turn: 0,
            end_turn: 1,
        };

        // Warmup
        let _ = prove_epoch(&trace, &rom, &epoch).unwrap();

        // Measure
        let iterations = 5;
        let mut total_duration = Duration::ZERO;

        for _ in 0..iterations {
            let start = Instant::now();
            let _ = prove_epoch(&trace, &rom, &epoch).unwrap();
            total_duration += start.elapsed();
        }

        let avg_secs = total_duration.as_secs_f64() / iterations as f64;
        let prove_hz = (steps as f64 / avg_secs).ceil() as u64;
        let prove_khz = prove_hz as f64 / 1_000.0;

        println!(
            "  {steps:>4} steps:  {prove_khz:>8.3} kHz  ({avg_secs:.4}s)",
        );
    }

    println!("\n========================================\n");

    // Register as criterion benchmark
    c.bench_function("worms8_epoch_frequency_report", |b| {
        let trace = setup_worms8_trace_with_turns(&rom, 64, 1);
        let epoch = Epoch {
            epoch_id: 0,
            start_state_hash: [0u8; 32],
            end_state_hash: [0u8; 32],
            input_commitment: [0u8; 32],
            instruction_count: 64,
            turn_count: 1,
            prev_proof_hash: [0u8; 32],
            start_turn: 0,
            end_turn: 1,
        };
        b.iter(|| black_box(prove_epoch(&trace, &rom, &epoch).unwrap()));
    });
}

criterion_group!(
    benches,
    bench_trace_generation,
    bench_proof_generation,
    bench_verification,
    bench_e2e,
    bench_proving_frequency,
);

criterion_group!(
    worms8_benches,
    bench_worms8_proof_generation,
    bench_worms8_verification,
    bench_worms8_proving_frequency,
);

criterion_group!(
    worms8_epoch_benches,
    bench_worms8_epoch_proving,
    bench_worms8_epoch_chain_proving,
    bench_worms8_epoch_frequency,
);

// ============================================
// Game Trace Benchmarks (from dumped files)
// ============================================

/// Benchmark proving with a real game trace dumped from play-worms8.
///
/// To generate a trace file:
/// ```bash
/// cargo run --features "ui,stwo" --release -- play-worms8 --dump-trace game.trace
/// ```
///
/// Then run benchmarks:
/// ```bash
/// cargo bench --features stwo -- game_trace
/// ```
fn bench_game_trace_proving(c: &mut Criterion) {
    let trace_path = "game.trace";
    if !std::path::Path::new(trace_path).exists() {
        println!("Skipping game trace benchmark - no game.trace file found");
        println!("Generate one with: cargo run --features \"ui,stwo\" -- play-worms8 --dump-trace game.trace");
        return;
    }

    println!("\n========================================");
    println!("Game Trace Proving Benchmark");
    println!("========================================\n");

    // Load the trace
    let trace_bytes = std::fs::read(trace_path).expect("Failed to read game.trace");
    let trace: Worms8Trace = bincode::deserialize(&trace_bytes).expect("Failed to deserialize trace");

    println!("Loaded game trace:");
    println!("  - Steps: {}", trace.steps.len());
    println!("  - Total mem ops: {}", trace.total_mem_ops());
    println!("  - Total display ops: {}", trace.total_display_ops());
    println!("  - Total terrain ops: {}", trace.total_terrain_ops());

    let rom: Vec<u8> = Vec::new(); // Empty ROM for synthetic traces

    let mut group = c.benchmark_group("game_trace");
    group.sample_size(10); // Fewer samples for long traces

    group.throughput(Throughput::Elements(trace.steps.len() as u64));
    group.bench_function("prove_full_game", |b| {
        b.iter(|| black_box(worms8_prove(&trace, &rom).unwrap()));
    });

    // Also measure verification
    let proof = worms8_prove(&trace, &rom).expect("Proof generation failed");
    group.bench_function("verify_full_game", |b| {
        b.iter(|| black_box(worms8_verify(&proof, &rom).unwrap()));
    });

    group.finish();

    println!("\n========================================\n");
}

/// Frequency benchmark for game traces with detailed breakdown.
fn bench_game_trace_frequency(c: &mut Criterion) {
    let trace_path = "game.trace";
    if !std::path::Path::new(trace_path).exists() {
        return;
    }

    let trace_bytes = std::fs::read(trace_path).expect("Failed to read game.trace");
    let trace: Worms8Trace = bincode::deserialize(&trace_bytes).expect("Failed to deserialize trace");
    let rom: Vec<u8> = Vec::new();

    println!("\n========================================");
    println!("Game Trace Proving Frequency");
    println!("========================================\n");

    // Warmup
    let _ = worms8_prove(&trace, &rom).unwrap();

    // Measure
    let iterations = 3;
    let mut total_duration = Duration::ZERO;

    for _ in 0..iterations {
        let start = Instant::now();
        let _ = worms8_prove(&trace, &rom).unwrap();
        total_duration += start.elapsed();
    }

    let avg_secs = total_duration.as_secs_f64() / iterations as f64;
    let steps = trace.steps.len() as f64;
    let prove_hz = (steps / avg_secs).ceil() as u64;
    let prove_khz = prove_hz as f64 / 1_000.0;

    println!(
        "  {steps:>6} steps:  {prove_khz:>8.3} kHz  ({avg_secs:.4}s)",
        steps = trace.steps.len(),
    );
    println!();
    println!("  Trace complexity:");
    println!("    - Memory ops: {}", trace.total_mem_ops());
    println!("    - Display ops: {}", trace.total_display_ops());
    println!("    - Terrain ops: {}", trace.total_terrain_ops());

    println!("\n========================================\n");

    // Register as criterion benchmark
    c.bench_function("game_trace_frequency_report", |b| {
        b.iter(|| black_box(worms8_prove(&trace, &rom).unwrap()));
    });
}

criterion_group!(
    game_trace_benches,
    bench_game_trace_proving,
    bench_game_trace_frequency,
);

criterion_main!(benches, worms8_benches, worms8_epoch_benches, game_trace_benches);
