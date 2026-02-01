//! Full Game Trace Integration Tests
//!
//! This module runs a full WORMS-8 game simulation, generates execution traces,
//! and optionally dumps them for CI benchmarking and profiling.
//!
//! Run with: cargo test --features stwo --test full_game_trace -- --nocapture
//!
//! To dump traces to a file: DUMP_TRACE=1 cargo test --features stwo --test full_game_trace

#![cfg(feature = "stwo")]

use std::env;
use std::fs::File;
use std::io::Write;
use std::time::Instant;

use chip8_stwo_vm::worms8::asm::Epoch;
use chip8_stwo_vm::worms8::trace::{StepWitness, Trace as Worms8Trace, TraceStats};
use chip8_stwo_vm::worms8::vm::Worms8;

use chip8_stwo_vm::prover::worms8::{
    prove::prove_epoch,
    prove::prove_execution as worms8_prove,
    verify::verify_epoch_proof,
    verify::verify_proof as worms8_verify,
    IncrementalProver,
};

/// Simple game ROM that simulates turn-based gameplay
fn game_simulation_rom() -> Vec<u8> {
    vec![
        // Initialize game state
        0x60, 0x00, // LD V0, 0 (turn counter)
        0x61, 0x04, // LD V1, 4 (max turns)
        0x62, 0x64, // LD V2, 100 (worm health)
        0x63, 0x00, // LD V3, 0 (current worm)
        // Main game loop
        0x70, 0x01, // ADD V0, 1 (increment turn)
        0x72, 0xF6, // ADD V2, -10 (damage, wraps to 246 but simulates damage)
        0x50, 0x10, // SE V0, V1 (skip if turns done)
        0x12, 0x08, // JP to main loop (offset 8)
        // Game over
        0x00, 0x00, // HALT
    ]
}

/// Generate a trace from game simulation with turn numbers
fn generate_game_trace(rom: &[u8], max_steps: usize, turns_per_epoch: u32) -> (Worms8Trace, Worms8) {
    use blake2::{Blake2s256, Digest};

    let mut vm = Worms8::with_seed(12345);
    vm.load_rom(rom);

    let mut hasher = Blake2s256::new();
    hasher.update(rom);
    let rom_hash: [u8; 32] = hasher.finalize().into();

    let initial_state = vm.state.clone();
    let mut trace = Worms8Trace::new(12345, rom_hash, initial_state);

    // Simulate turn boundaries (every N instructions is a turn)
    let instructions_per_turn = 10;
    let mut current_turn = 0u32;
    let mut instructions_in_turn = 0;

    for step_num in 0..max_steps {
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

        // Advance turn counter
        instructions_in_turn += 1;
        if instructions_in_turn >= instructions_per_turn {
            instructions_in_turn = 0;
            current_turn += 1;
        }
    }

    trace.finalize(vm.state.clone(), trace.steps.len() as u64, None);
    (trace, vm)
}

fn compute_state_hash(vm: &Worms8) -> [u8; 32] {
    use blake2::{Blake2s256, Digest};
    let mut hasher = Blake2s256::new();
    hasher.update(&vm.state.pc.to_le_bytes());
    hasher.update(&vm.state.v);
    hasher.update(&vm.state.acc.to_le_bytes());
    hasher.finalize().into()
}

#[test]
fn test_full_game_trace_generation() {
    let rom = game_simulation_rom();
    let (trace, _vm) = generate_game_trace(&rom, 100, 4);

    assert!(!trace.steps.is_empty(), "Trace should have steps");

    let stats = TraceStats::from_trace(&trace);
    println!("\n=== Full Game Trace Stats ===");
    println!("Steps: {}", stats.steps);
    println!("Memory reads: {}", stats.mem_reads);
    println!("Memory writes: {}", stats.mem_writes);
    println!("Display ops: {}", stats.display_ops);
    println!("Terrain ops: {}", stats.terrain_ops);
    println!("Physics ops: {}", stats.physics_ops);
    println!("RNG ops: {}", stats.rng_ops);
    println!("=============================\n");
}

#[test]
fn test_full_game_prove_and_verify() {
    let rom = game_simulation_rom();
    let (trace, _vm) = generate_game_trace(&rom, 50, 4);

    println!("\n=== Full Game Prove & Verify ===");
    println!("Trace steps: {}", trace.steps.len());

    let start = Instant::now();
    let proof = worms8_prove(&trace, &rom).expect("Proof generation failed");
    let prove_time = start.elapsed();

    println!("Proof generated in {:?}", prove_time);
    println!("Proof size: {} bytes", proof.stark_proof_bytes.len());

    let start = Instant::now();
    worms8_verify(&proof, &rom).expect("Verification failed");
    let verify_time = start.elapsed();

    println!("Verified in {:?}", verify_time);
    println!("================================\n");
}

#[test]
fn test_incremental_epoch_proving() {
    let rom = game_simulation_rom();
    let turns_per_epoch = 2;
    let (trace, vm) = generate_game_trace(&rom, 50, turns_per_epoch);

    println!("\n=== Incremental Epoch Proving ===");

    let _prover = IncrementalProver::new(rom.clone());
    let initial_hash = compute_state_hash(&vm);

    // Simulate epoch boundaries
    let total_turns = trace.steps.iter().map(|s| s.turn_number).max().unwrap_or(0) + 1;
    let epochs_count = (total_turns + turns_per_epoch - 1) / turns_per_epoch;

    println!("Total turns: {}", total_turns);
    println!("Epochs to prove: {}", epochs_count);

    // Prove each epoch
    let mut epoch_proofs = Vec::new();
    let mut total_prove_time = std::time::Duration::ZERO;

    for epoch_id in 0..epochs_count.min(3) {
        // Limit to 3 epochs for test speed
        let start_turn = epoch_id * turns_per_epoch;
        let end_turn = ((epoch_id + 1) * turns_per_epoch).min(total_turns);

        let prev_hash = if epoch_id == 0 {
            [0u8; 32]
        } else {
            epoch_proofs.last().map(|p: &chip8_stwo_vm::prover::worms8::EpochProof| p.proof_hash()).unwrap_or([0u8; 32])
        };

        let epoch = Epoch {
            epoch_id,
            start_state_hash: initial_hash,
            end_state_hash: initial_hash,
            input_commitment: [0u8; 32],
            instruction_count: 0,
            turn_count: end_turn - start_turn,
            prev_proof_hash: prev_hash,
            start_turn,
            end_turn,
        };

        let start = Instant::now();
        let proof = prove_epoch(&trace, &rom, &epoch).expect("Epoch proof failed");
        let epoch_time = start.elapsed();
        total_prove_time += epoch_time;

        println!(
            "  Epoch {}: turns {}-{}, proved in {:?}",
            epoch_id, start_turn, end_turn, epoch_time
        );

        // Verify epoch
        let prev_proof = if epoch_id == 0 {
            None
        } else {
            epoch_proofs.last()
        };
        verify_epoch_proof(&proof, &rom, prev_proof).expect("Epoch verification failed");

        epoch_proofs.push(proof);
    }

    println!("\nTotal proving time: {:?}", total_prove_time);
    println!("Epochs proven: {}", epoch_proofs.len());
    println!("==================================\n");
}

#[test]
fn test_trace_dump_for_ci() {
    let rom = game_simulation_rom();
    let (trace, _vm) = generate_game_trace(&rom, 100, 4);

    // Dump trace if DUMP_TRACE env var is set
    if env::var("DUMP_TRACE").is_ok() {
        let trace_bytes = trace.to_bytes();
        let filename = "target/worms8_game_trace.bin";

        let mut file = File::create(filename).expect("Failed to create trace file");
        file.write_all(&trace_bytes).expect("Failed to write trace");

        println!("\n=== Trace Dumped ===");
        println!("File: {}", filename);
        println!("Size: {} bytes", trace_bytes.len());
        println!("Steps: {}", trace.steps.len());
        println!("===================\n");
    }

    // Always print stats for CI
    let stats = TraceStats::from_trace(&trace);
    println!("\n=== CI Trace Metrics ===");
    println!("steps={}", stats.steps);
    println!("mem_reads={}", stats.mem_reads);
    println!("mem_writes={}", stats.mem_writes);
    println!("unique_addresses={}", stats.unique_addresses);
    println!("========================\n");
}

#[test]
fn test_proving_performance_metrics() {
    let rom = game_simulation_rom();

    println!("\n=== Proving Performance Metrics ===");

    for steps in [16, 32, 64] {
        let (trace, _vm) = generate_game_trace(&rom, steps, 4);

        // Warmup
        let _ = worms8_prove(&trace, &rom);

        // Measure
        let iterations = 3;
        let mut total_time = std::time::Duration::ZERO;

        for _ in 0..iterations {
            let start = Instant::now();
            let _ = worms8_prove(&trace, &rom).unwrap();
            total_time += start.elapsed();
        }

        let avg_secs = total_time.as_secs_f64() / iterations as f64;
        let steps_per_sec = trace.steps.len() as f64 / avg_secs;
        let khz = steps_per_sec / 1000.0;

        println!(
            "  {:>3} steps: {:>8.2} kHz ({:.4}s avg)",
            trace.steps.len(),
            khz,
            avg_secs
        );
    }

    println!("====================================\n");
}
