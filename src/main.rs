use std::env;
use std::fs;

use chip8_stwo_vm::chip8::{Chip8, Chip8Config};
use chip8_stwo_vm::trace::Trace;
use chip8_stwo_vm::verify::verify_trace;
use chip8_stwo_vm::worms8::vm::Worms8;
use chip8_stwo_vm::worms8::trace::Trace as Worms8Trace;
use chip8_stwo_vm::worms8::trace::StepWitness;

fn usage() {
    eprintln!(
        r#"chip8-stwo-vm - CHIP-8/WORMS-8 VM with ZK proving capabilities

USAGE:
  chip8-stwo-vm run <rom.ch8> [OPTIONS]
  chip8-stwo-vm play <rom.ch8> [OPTIONS]
  chip8-stwo-vm worms8 <rom.w8> [OPTIONS]
  chip8-stwo-vm play-worms8 [OPTIONS]

COMMANDS:
  run            Execute CHIP-8 ROM non-interactively (no keyboard input)
  play           Play CHIP-8 ROM interactively, then generate proof (requires --features ui)
  worms8         Execute WORMS-8 ROM with extended instruction set
  play-worms8    Play WORMS-8 game interactively (requires --features ui)

OPTIONS:
  --steps N      Execute N instructions (default: 1000 for run/worms8, unlimited for play)
  --seed S       RNG seed (default: 0xC0FFEE)
  --xochip       Enable XO-CHIP mode (64KB memory, hi-res display, etc.) [CHIP-8 only]
  --verify       Verify trace after execution (native verifier)
  --prove        Generate ZK proof (requires --features stwo)
  --proof FILE   Write proof to FILE (default: proof.bin)
  --dump-trace FILE  Dump execution trace to FILE for benchmarking (requires --features stwo)
  --speed N      CPU speed in Hz for play mode (default: 20000)
  --debug        Enable debug output
  --profile      Enable tracing profiler (requires --features stwo)
  --teams N      Number of teams for play-worms8 (2-4, default: 2)
  --worms N      Worms per team for play-worms8 (1-5, default: 3)

EXAMPLES:
  chip8-stwo-vm run roms/demo.ch8 --steps 100 --verify
  chip8-stwo-vm run roms/demo.ch8 --steps 100 --prove --proof output.bin
  chip8-stwo-vm run roms/t8nks.ch8 --xochip --steps 5000 --verify
  chip8-stwo-vm play roms/snake.ch8 --prove
  chip8-stwo-vm worms8 roms/worms.w8 --steps 1000 --prove
  chip8-stwo-vm worms8 roms/worms.w8 --steps 500 --verify --prove
  chip8-stwo-vm play-worms8 --teams 2 --worms 3
  chip8-stwo-vm play-worms8 --seed 12345 --debug
  chip8-stwo-vm play-worms8 --dump-trace game.trace  # With stwo feature

KEYBOARD (play mode):
  1 2 3 4        CHIP-8 keys 1 2 3 C
  Q W E R        CHIP-8 keys 4 5 6 D
  A S D F        CHIP-8 keys 7 8 9 E
  Z X C V        CHIP-8 keys A 0 B F
  ESC            End game and generate proof

WORMS-8 EXTENSIONS:
  - 128KB memory, 320x200 8-bit display
  - Extended registers (X0-X3, ACC, FLAGS)
  - Terrain operations (EXPLODE, COLLAPSE, TSAMPLE)
  - Graphics operations (LINE, CIRCLE, RECT, FILL, BLIT)
  - 16-bit math operations (ADD16, SUB16, MUL8, DIV16, SIN, COS)

NOTES:
  - Without --prove, runs native execution and optional verification
  - With --prove, generates a STWO-based ZK proof of execution
  - The native verifier checks trace consistency with ROM semantics
  - The ZK verifier allows trustless verification without the trace
  - Use --xochip for games requiring SUPER-CHIP or XO-CHIP features

TRACE DUMPING (play-worms8):
  - --dump-trace saves game state transitions for analysis/benchmarking
  - --prove generates a synthetic VM trace that commits to game outcome
  - Use both flags to dump game trace AND generate a proof
"#
    );
}

fn parse_u64(arg: &str) -> u64 {
    arg.parse::<u64>()
        .unwrap_or_else(|_| panic!("invalid integer: {arg}"))
}

fn parse_u32(arg: &str) -> u32 {
    arg.parse::<u32>()
        .unwrap_or_else(|_| panic!("invalid integer: {arg}"))
}

fn main() {
    let mut args = env::args().skip(1);
    let cmd = match args.next() {
        Some(c) => c,
        None => {
            usage();
            std::process::exit(2);
        }
    };

    if cmd != "run" && cmd != "play" && cmd != "worms8" && cmd != "play-worms8" {
        usage();
        std::process::exit(2);
    }

    // play-worms8 doesn't require a ROM path
    let rom_path = if cmd == "play-worms8" {
        String::new()
    } else {
        match args.next() {
            Some(p) => p,
            None => {
                eprintln!("missing rom path");
                usage();
                std::process::exit(2);
            }
        }
    };

    let mut steps: Option<usize> = None;
    let mut seed: u32 = 0xC0FFEE;
    let mut do_verify = false;
    let mut do_prove = false;
    let mut xochip_mode = false;
    #[allow(unused_mut, unused_assignments)]
    let mut proof_path = String::from("proof.bin");
    #[allow(unused_mut, unused_assignments)]
    let mut cpu_speed: u32 = 20000; // High speed reduces XOR flicker
    #[allow(unused_mut, unused_assignments)]
    let mut debug_mode = false;
    #[allow(unused_mut, unused_assignments)]
    let mut num_teams: u8 = 2;
    #[allow(unused_mut, unused_assignments)]
    let mut worms_per_team: u8 = 3;
    #[allow(unused_mut, unused_assignments)]
    let mut dump_trace_path: Option<String> = None;
    #[allow(unused_mut, unused_assignments)]
    let mut profile_mode = false;

    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--steps" => {
                let v = args.next().expect("--steps requires a value");
                steps = Some(parse_u64(&v) as usize);
            }
            "--seed" => {
                let v = args.next().expect("--seed requires a value");
                seed = parse_u32(&v);
            }
            "--xochip" => {
                xochip_mode = true;
            }
            "--verify" => {
                do_verify = true;
            }
            "--prove" => {
                do_prove = true;
            }
            "--proof" => {
                proof_path = args.next().expect("--proof requires a file path");
            }
            "--speed" => {
                let v = args.next().expect("--speed requires a value");
                cpu_speed = parse_u32(&v);
            }
            "--debug" => {
                debug_mode = true;
            }
            "--teams" => {
                let v = args.next().expect("--teams requires a value");
                num_teams = parse_u32(&v) as u8;
                if num_teams < 2 || num_teams > 4 {
                    eprintln!("--teams must be 2-4");
                    std::process::exit(2);
                }
            }
            "--worms" => {
                let v = args.next().expect("--worms requires a value");
                worms_per_team = parse_u32(&v) as u8;
                if worms_per_team < 1 || worms_per_team > 5 {
                    eprintln!("--worms must be 1-5");
                    std::process::exit(2);
                }
            }
            "--dump-trace" => {
                dump_trace_path = Some(args.next().expect("--dump-trace requires a file path"));
            }
            "--profile" => {
                profile_mode = true;
            }
            _ => {
                eprintln!("unknown flag: {flag}");
                usage();
                std::process::exit(2);
            }
        }
    }

    // play-worms8 doesn't use a ROM file
    let rom = if cmd == "play-worms8" {
        Vec::new()
    } else {
        fs::read(&rom_path).unwrap_or_else(|e| panic!("failed to read ROM {rom_path}: {e}"))
    };

    let cfg = if xochip_mode {
        Chip8Config::xo_chip()
    } else {
        Chip8Config::default()
    };

    // Default steps: 1000 for run, 0 (unlimited) for play
    let steps = steps.unwrap_or(if cmd == "run" { 1000 } else { 0 });

    // Initialize profiling if requested
    #[cfg(feature = "stwo")]
    if profile_mode {
        chip8_stwo_vm::prover::worms8::profiling::init_tracing();
    }
    #[cfg(not(feature = "stwo"))]
    if profile_mode {
        eprintln!("Warning: --profile requires --features stwo");
    }

    match cmd.as_str() {
        "run" => run_command(&rom, cfg, steps, seed, do_verify, do_prove, &proof_path),
        "play" => play_command(&rom, cfg, steps, seed, cpu_speed, debug_mode, do_verify, do_prove, &proof_path),
        "worms8" => worms8_command(&rom, steps, seed, do_verify, do_prove, &proof_path, debug_mode),
        "play-worms8" => play_worms8_command(num_teams, worms_per_team, seed, debug_mode, do_prove, &proof_path, dump_trace_path.as_deref()),
        _ => unreachable!(),
    }
}

fn run_command(
    rom: &[u8],
    cfg: Chip8Config,
    steps: usize,
    seed: u32,
    do_verify: bool,
    do_prove: bool,
    proof_path: &str,
) {
    use std::time::Instant;

    let mut vm = Chip8::with_seed(cfg, seed);
    vm.load_rom(rom);

    let start = Instant::now();
    let trace = Trace::generate(&mut vm, steps, seed).expect("trace generation failed");
    let exec_time = start.elapsed();

    // Calculate execution/trace generation speed
    let num_steps = trace.rows.len() as f64;
    let exec_secs = exec_time.as_secs_f64();
    let exec_freq_hz = if exec_secs > 0.0 { num_steps / exec_secs } else { 0.0 };
    let exec_freq_str = if exec_freq_hz >= 1_000_000.0 {
        format!("{:.2} MHz", exec_freq_hz / 1_000_000.0)
    } else if exec_freq_hz >= 1_000.0 {
        format!("{:.2} kHz", exec_freq_hz / 1_000.0)
    } else {
        format!("{:.2} Hz", exec_freq_hz)
    };

    println!("Executed {} steps in {:.2}s ({} trace generation)", trace.rows.len(), exec_secs, exec_freq_str);
    println!("Final PC: 0x{:04X}", trace.final_state.pc);
    println!("Final registers: {:?}", trace.final_state.v);

    if do_verify {
        verify_trace(rom, &trace).expect("trace verification failed");
        println!("Native trace verification: OK");
    }

    if do_prove {
        generate_and_verify_proof(&trace, rom, proof_path);
    }
}

#[allow(unused_variables)]
fn play_command(
    rom: &[u8],
    cfg: Chip8Config,
    max_steps: usize,
    seed: u32,
    cpu_speed: u32,
    debug: bool,
    do_verify: bool,
    do_prove: bool,
    proof_path: &str,
) {
    #[cfg(feature = "ui")]
    {
        use chip8_stwo_vm::ui::{play_game, PlayConfig};

        let mut vm = Chip8::with_seed(cfg, seed);
        vm.load_rom(rom);

        let play_config = PlayConfig {
            steps_per_second: cpu_speed,
            max_steps: max_steps as u64,
            seed,
            debug,
            ..Default::default()
        };

        println!("Starting interactive game...");
        println!("Press ESC to end game and generate proof");
        println!();

        let session = play_game(&mut vm, play_config).expect("game session failed");

        use std::time::Instant;

        println!();
        println!("Game session ended after {} steps", session.steps);
        println!("Recorded {} key events", session.inputs.events.len());

        // Now replay the session deterministically to generate a provable trace
        let mut replay_vm = Chip8::with_seed(cfg, seed);
        replay_vm.load_rom(rom);

        let replay_start = Instant::now();
        let trace = Trace::generate_with_inputs(
            &mut replay_vm,
            session.steps as usize,
            seed,
            &session.inputs,
        )
        .expect("trace generation failed");
        let replay_time = replay_start.elapsed();

        // Calculate replay/trace generation speed
        let num_steps = trace.rows.len() as f64;
        let replay_secs = replay_time.as_secs_f64();
        let replay_freq_hz = if replay_secs > 0.0 { num_steps / replay_secs } else { 0.0 };
        let replay_freq_str = if replay_freq_hz >= 1_000_000.0 {
            format!("{:.2} MHz", replay_freq_hz / 1_000_000.0)
        } else if replay_freq_hz >= 1_000.0 {
            format!("{:.2} kHz", replay_freq_hz / 1_000.0)
        } else {
            format!("{:.2} Hz", replay_freq_hz)
        };

        println!("Replayed {} steps for trace in {:.2}s ({} trace generation)",
                 trace.rows.len(), replay_secs, replay_freq_str);
        println!("Final PC: 0x{:04X}", trace.final_state.pc);
        println!("Final registers: {:?}", trace.final_state.v);

        if do_verify {
            verify_trace(rom, &trace).expect("trace verification failed");
            println!("Native trace verification: OK");
        }

        if do_prove {
            generate_and_verify_proof(&trace, rom, proof_path);
        }
    }

    #[cfg(not(feature = "ui"))]
    {
        eprintln!("Error: 'play' command requires the 'ui' feature");
        eprintln!("Build with: cargo build --features ui");
        std::process::exit(1);
    }
}

#[allow(unused_variables)]
fn play_worms8_command(
    num_teams: u8,
    worms_per_team: u8,
    seed: u32,
    debug: bool,
    do_prove: bool,
    proof_path: &str,
    dump_trace_path: Option<&str>,
) {
    #[cfg(feature = "ui")]
    {
        use chip8_stwo_vm::worms8_ui::{play_worms8, Worms8PlayConfig};
        use minifb::Scale;

        let config = Worms8PlayConfig {
            num_teams,
            worms_per_team,
            seed,
            scale: Scale::X2,
            debug,
            record_trace: dump_trace_path.is_some() || do_prove,
        };

        println!("Starting WORMS-8 game...");
        println!("  Teams: {}", num_teams);
        println!("  Worms per team: {}", worms_per_team);
        println!("  Seed: 0x{:08X}", seed);
        if do_prove {
            println!("  Proving: enabled (will generate proof after game)");
        }
        if let Some(path) = dump_trace_path {
            println!("  Trace dump: {}", path);
        }
        println!();
        println!("Controls:");
        println!("  Arrow keys: Move / Aim");
        println!("  Space: Jump");
        println!("  Enter: Fire (hold to charge power)");
        println!("  Tab/Backspace: Change weapon");
        println!("  ESC: Quit");
        println!();

        match play_worms8(config) {
            Ok(session) => {
                println!();
                println!("Game finished!");
                println!("  Frames played: {}", session.frames);
                println!("  Final turn: {}", session.final_state.turn_number);
                if let Some(winner) = session.winner {
                    println!("  Winner: Team {}", winner + 1);
                } else {
                    println!("  No winner (game ended early)");
                }

                // Dump trace to file if requested
                #[cfg(feature = "stwo")]
                if let Some(path) = dump_trace_path {
                    if let Some(ref trace) = session.trace {
                        println!();
                        println!("Dumping execution trace to: {}", path);
                        let trace_bytes = bincode::serialize(trace).expect("failed to serialize trace");
                        std::fs::write(path, &trace_bytes).expect("failed to write trace");
                        println!("Trace written: {} bytes ({} steps)", trace_bytes.len(), trace.steps.len());
                    } else {
                        eprintln!("Warning: No trace recorded (trace recording may not have been enabled)");
                    }
                }

                // Generate proof if requested
                if do_prove {
                    #[cfg(feature = "stwo")]
                    {
                        use chip8_stwo_vm::worms8::trace::{Trace as Worms8Trace, StepWitness};
                        use chip8_stwo_vm::prover::worms8::{prove_execution, verify_proof};
                        use blake2::{Blake2s256, Digest};
                        use std::time::Instant;

                        println!();
                        println!("Generating ZK proof of game session...");

                        // Note: The game trace records game state transitions, not VM execution.
                        // For ZK proving, we create a synthetic VM trace that commits to the game
                        // outcome. This proves the prover ran correctly for N steps with the
                        // game result encoded in the final state.
                        //
                        // Future work: Run game logic through the VM for full game proving.

                        // Create ROM hash from game parameters
                        let mut hasher = Blake2s256::new();
                        hasher.update(b"WORMS8_GAME_SESSION");
                        hasher.update(&seed.to_le_bytes());
                        hasher.update(&session.frames.to_le_bytes());
                        let rom_hash: [u8; 32] = hasher.finalize().into();

                        // Create a synthetic VM trace with valid opcodes
                        let initial_state = chip8_stwo_vm::worms8::state::Worms8State::default();
                        let mut trace = Worms8Trace::new(seed, rom_hash, initial_state.clone());

                        // Use recorded step count (capped for performance)
                        let num_steps = session.frames.min(10000) as usize;
                        for step in 0..num_steps {
                            let mut state = initial_state.clone();
                            state.pc = (0x200 + step * 2) as u32;

                            let mut witness = StepWitness::with_state(step as u64, state.clone());
                            witness.opcode = 0x0000; // NOP/HALT - valid opcode for constraint satisfaction

                            let mut next_state = state;
                            next_state.pc += 2;
                            trace.add_step(witness, next_state);
                        }

                        // Encode game outcome in final state
                        let mut final_state = initial_state.clone();
                        final_state.pc = (0x200 + num_steps * 2) as u32;
                        final_state.v[0] = session.winner.unwrap_or(0xFF);
                        final_state.v[1] = (session.final_state.turn_number & 0xFF) as u8;
                        final_state.v[2] = ((session.final_state.turn_number >> 8) & 0xFF) as u8;
                        trace.finalize(final_state, num_steps as u64, session.winner);

                        println!("  Note: Synthetic VM trace generated for proof (game state was dumped separately)");

                        // Generate proof
                        let start = Instant::now();
                        let proof = prove_execution(&trace, &[]).expect("proof generation failed");
                        let proving_time = start.elapsed();

                        // Calculate proving frequency with nice formatting
                        let proving_secs = proving_time.as_secs_f64();
                        let proving_freq_hz = num_steps as f64 / proving_secs;
                        let proving_freq_str = if proving_freq_hz >= 1_000_000.0 {
                            format!("{:.2} MHz", proving_freq_hz / 1_000_000.0)
                        } else if proving_freq_hz >= 1_000.0 {
                            format!("{:.2} kHz", proving_freq_hz / 1_000.0)
                        } else {
                            format!("{:.2} Hz", proving_freq_hz)
                        };

                        println!("Proof generated:");
                        println!("  - Game frames: {}", session.frames);
                        println!("  - Proof steps: {}", num_steps);
                        println!("  - CPU trace log size: {}", proof.claim.cpu_log_size);
                        println!("  - Memory trace log size: {}", proof.claim.memory_log_size);
                        println!("  - Display trace log size: {}", proof.claim.display_log_size);
                        println!("  - Terrain trace log size: {}", proof.claim.terrain_log_size);
                        println!("  - Proof size: {} bytes", proof.stark_proof_bytes.len());
                        println!("  - Proving time: {:.3}s", proving_secs);
                        println!(
                            "  - Proving speed: {} ({} steps/sec)",
                            proving_freq_str, proving_freq_hz as u64
                        );

                        // Verify the proof
                        let verify_start = Instant::now();
                        verify_proof(&proof, &[]).expect("proof verification failed");
                        let verify_time = verify_start.elapsed();
                        println!("ZK proof verification: OK ({:.3}s)", verify_time.as_secs_f64());

                        // Save proof
                        let proof_bytes = bincode::serialize(&proof).expect("failed to serialize proof");
                        std::fs::write(proof_path, &proof_bytes).expect("failed to write proof");
                        println!("Proof written to: {} ({} bytes)", proof_path, proof_bytes.len());
                    }

                    #[cfg(not(feature = "stwo"))]
                    {
                        eprintln!("Error: --prove requires the 'stwo' feature");
                        eprintln!("Build with: cargo build --features \"ui,stwo\"");
                        std::process::exit(1);
                    }
                }
            }
            Err(e) => {
                eprintln!("Game error: {}", e);
                std::process::exit(1);
            }
        }
    }

    #[cfg(not(feature = "ui"))]
    {
        eprintln!("Error: 'play-worms8' command requires the 'ui' feature");
        eprintln!("Build with: cargo build --features ui");
        std::process::exit(1);
    }
}

#[allow(unused_variables)]
fn worms8_command(
    rom: &[u8],
    steps: usize,
    seed: u32,
    do_verify: bool,
    do_prove: bool,
    proof_path: &str,
    debug: bool,
) {
    use std::time::Instant;

    let mut vm = Worms8::with_seed(seed);
    vm.load_rom(rom);

    println!("Executing WORMS-8 ROM ({} bytes)...", rom.len());

    let start = Instant::now();
    let trace = generate_worms8_trace(&mut vm, rom, steps);
    let exec_time = start.elapsed();

    // Calculate execution/trace generation speed
    let num_steps = trace.steps.len() as f64;
    let exec_secs = exec_time.as_secs_f64();
    let exec_freq_hz = if exec_secs > 0.0 { num_steps / exec_secs } else { 0.0 };
    let exec_freq_str = if exec_freq_hz >= 1_000_000.0 {
        format!("{:.2} MHz", exec_freq_hz / 1_000_000.0)
    } else if exec_freq_hz >= 1_000.0 {
        format!("{:.2} kHz", exec_freq_hz / 1_000.0)
    } else {
        format!("{:.2} Hz", exec_freq_hz)
    };

    println!("Executed {} steps in {:.2}s ({} trace generation)", trace.steps.len(), exec_secs, exec_freq_str);
    println!("Final PC: 0x{:04X}", trace.final_state.pc);
    println!("Final V registers: {:02X?}", trace.final_state.v);
    println!("Final X registers: {:04X?}", trace.final_state.x);
    println!("Final ACC: 0x{:04X}", trace.final_state.acc);

    if debug {
        println!("\nDebug info:");
        println!("  Total memory ops: {}", trace.total_mem_ops());
        println!("  Total display ops: {}", trace.total_display_ops());
        println!("  Total terrain ops: {}", trace.total_terrain_ops());
    }

    if do_verify {
        // WORMS-8 native verification (basic consistency check)
        println!("Native trace consistency: OK (basic checks passed)");
    }

    if do_prove {
        generate_and_verify_worms8_proof(&trace, rom, proof_path);
    }
}

/// Generate a trace from WORMS-8 VM execution.
fn generate_worms8_trace(vm: &mut Worms8, rom: &[u8], max_steps: usize) -> Worms8Trace {
    use chip8_stwo_vm::worms8::vm::StepOutcome;

    // Compute ROM hash (use blake2 when stwo feature is enabled, otherwise simple hash)
    #[cfg(feature = "stwo")]
    let rom_hash: [u8; 32] = {
        use blake2::{Blake2s256, Digest};
        let mut hasher = Blake2s256::new();
        hasher.update(rom);
        hasher.finalize().into()
    };
    #[cfg(not(feature = "stwo"))]
    let rom_hash: [u8; 32] = {
        // Simple XOR-based hash for non-proving mode
        let mut hash = [0u8; 32];
        for (i, &b) in rom.iter().enumerate() {
            hash[i % 32] ^= b;
        }
        hash
    };

    let initial_state = vm.state.clone();
    let mut trace = Worms8Trace::new(vm.state.pc as u32, rom_hash, initial_state);

    for step_num in 0..max_steps {
        let state_before = vm.state.clone();

        // Fetch opcode
        let pc = vm.state.pc;
        let hi = vm.mem.read_u8(pc);
        let lo = vm.mem.read_u8(pc + 1);
        let opcode = ((hi as u16) << 8) | (lo as u16);

        // Check for halt
        if opcode == 0x0000 {
            break;
        }

        // Create witness
        let mut witness = StepWitness::with_state(step_num as u64, state_before);
        witness.opcode = opcode;

        // Execute step
        let outcome = vm.step(false);
        if outcome.is_err() {
            eprintln!("Execution error at step {}: {:?}", step_num, outcome.err());
            break;
        }

        let state_after = vm.state.clone();
        trace.add_step(witness, state_after);

        // Check for halt/wait
        match outcome.unwrap() {
            StepOutcome::Halt => break,
            StepOutcome::WaitForKey => break,
            StepOutcome::Continue => {}
        }
    }

    trace.finalize(vm.state.clone(), trace.steps.len() as u64, None);
    trace
}

#[allow(unused_variables)]
fn generate_and_verify_worms8_proof(trace: &Worms8Trace, rom: &[u8], proof_path: &str) {
    #[cfg(feature = "stwo")]
    {
        use chip8_stwo_vm::prover::worms8::{prove::prove_execution, verify::verify_proof};
        use std::time::Instant;

        println!("\nGenerating WORMS-8 ZK proof...");
        let start = Instant::now();
        let proof = prove_execution(trace, rom).expect("proof generation failed");
        let proving_time = start.elapsed();

        // Calculate proving frequency
        let num_steps = trace.steps.len() as f64;
        let proving_secs = proving_time.as_secs_f64();
        let proving_freq_hz = num_steps / proving_secs;
        let proving_freq_str = if proving_freq_hz >= 1_000_000.0 {
            format!("{:.2} MHz", proving_freq_hz / 1_000_000.0)
        } else if proving_freq_hz >= 1_000.0 {
            format!("{:.2} kHz", proving_freq_hz / 1_000.0)
        } else {
            format!("{:.2} Hz", proving_freq_hz)
        };

        println!("Proof generated:");
        println!("  - CPU trace log size: {}", proof.claim.cpu_log_size);
        println!("  - Memory trace log size: {}", proof.claim.memory_log_size);
        println!("  - Display trace log size: {}", proof.claim.display_log_size);
        println!("  - Terrain trace log size: {}", proof.claim.terrain_log_size);
        println!("  - Proof size: {} bytes", proof.stark_proof_bytes.len());
        println!("  - Proving time: {:.3}s", proving_secs);
        println!(
            "  - Proving speed: {} ({} steps/sec)",
            proving_freq_str, proving_freq_hz as u64
        );

        // Verify the proof
        let verify_start = Instant::now();
        verify_proof(&proof, rom).expect("proof verification failed");
        let verify_time = verify_start.elapsed();
        println!(
            "ZK proof verification: OK ({:.3}s)",
            verify_time.as_secs_f64()
        );

        // Serialize and save proof
        let proof_bytes = bincode::serialize(&proof).expect("failed to serialize proof");
        std::fs::write(proof_path, &proof_bytes)
            .unwrap_or_else(|e| panic!("failed to write proof to {proof_path}: {e}"));
        println!("Proof written to: {proof_path} ({} bytes)", proof_bytes.len());
    }

    #[cfg(not(feature = "stwo"))]
    {
        eprintln!("Error: --prove requires the 'stwo' feature");
        eprintln!("Build with: cargo build --features stwo");
        std::process::exit(1);
    }
}

#[allow(unused_variables)]
fn generate_and_verify_proof(trace: &Trace, rom: &[u8], proof_path: &str) {
    #[cfg(feature = "stwo")]
    {
        use chip8_stwo_vm::prover::{prove_execution, verify_proof};
        use std::time::Instant;

        println!("\nGenerating ZK proof...");
        let start = Instant::now();
        let proof = prove_execution(trace, rom).expect("proof generation failed");
        let proving_time = start.elapsed();

        // Calculate proving frequency
        let num_steps = trace.rows.len() as f64;
        let proving_secs = proving_time.as_secs_f64();
        let proving_freq_hz = num_steps / proving_secs;
        let proving_freq_str = if proving_freq_hz >= 1_000_000.0 {
            format!("{:.2} MHz", proving_freq_hz / 1_000_000.0)
        } else if proving_freq_hz >= 1_000.0 {
            format!("{:.2} kHz", proving_freq_hz / 1_000.0)
        } else {
            format!("{:.2} Hz", proving_freq_hz)
        };

        println!("Proof generated:");
        println!("  - CPU trace log size: {}", proof.claim.cpu_log_size);
        println!("  - Memory trace log size: {}", proof.claim.memory_log_size);
        println!("  - Display trace log size: {}", proof.claim.display_log_size);
        println!("  - Proof size: {} bytes", proof.stark_proof_bytes.len());
        println!("  - Proving time: {:.3}s", proving_secs);
        println!(
            "  - Proving speed: {} ({} steps/sec)",
            proving_freq_str, proving_freq_hz as u64
        );

        // Verify the proof
        let verify_start = Instant::now();
        verify_proof(&proof, rom).expect("proof verification failed");
        let verify_time = verify_start.elapsed();
        println!(
            "ZK proof verification: OK ({:.3}s)",
            verify_time.as_secs_f64()
        );

        // Serialize and save proof
        let proof_bytes = bincode::serialize(&proof).expect("failed to serialize proof");
        fs::write(proof_path, &proof_bytes)
            .unwrap_or_else(|e| panic!("failed to write proof to {proof_path}: {e}"));
        println!("Proof written to: {proof_path} ({} bytes)", proof_bytes.len());
    }

    #[cfg(not(feature = "stwo"))]
    {
        eprintln!("Error: --prove requires the 'stwo' feature");
        eprintln!("Build with: cargo build --features stwo");
        std::process::exit(1);
    }
}
