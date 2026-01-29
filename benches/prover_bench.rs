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

criterion_group!(
    benches,
    bench_trace_generation,
    bench_proof_generation,
    bench_verification,
    bench_e2e,
    bench_proving_frequency,
);

criterion_main!(benches);
