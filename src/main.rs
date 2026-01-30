use std::env;
use std::fs;

use chip8_stwo_vm::chip8::{Chip8, Chip8Config};
use chip8_stwo_vm::trace::Trace;
use chip8_stwo_vm::verify::verify_trace;

fn usage() {
    eprintln!(
        r#"chip8-stwo-vm - CHIP-8 VM with ZK proving capabilities

USAGE:
  chip8-stwo-vm run <rom.ch8> [OPTIONS]

OPTIONS:
  --steps N      Execute N instructions (default: 1000)
  --seed S       RNG seed (default: 0xC0FFEE)
  --xochip       Enable XO-CHIP mode (64KB memory, hi-res display, etc.)
  --verify       Verify trace after execution (native verifier)
  --prove        Generate ZK proof (requires --features stwo)
  --proof FILE   Write proof to FILE (default: proof.bin)

EXAMPLES:
  chip8-stwo-vm run roms/demo.ch8 --steps 100 --verify
  chip8-stwo-vm run roms/demo.ch8 --steps 100 --prove --proof output.bin
  chip8-stwo-vm run roms/t8nks.ch8 --xochip --steps 5000 --verify

NOTES:
  - Without --prove, runs native execution and optional verification
  - With --prove, generates a STWO-based ZK proof of execution
  - The native verifier checks trace consistency with ROM semantics
  - The ZK verifier allows trustless verification without the trace
  - Use --xochip for games requiring SUPER-CHIP or XO-CHIP features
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

    if cmd != "run" {
        usage();
        std::process::exit(2);
    }

    let rom_path = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("missing rom path");
            usage();
            std::process::exit(2);
        }
    };

    let mut steps: usize = 1000;
    let mut seed: u32 = 0xC0FFEE;
    let mut do_verify = false;
    let mut do_prove = false;
    let mut xochip_mode = false;
    #[allow(unused_mut, unused_assignments)]
    let mut proof_path = String::from("proof.bin");

    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--steps" => {
                let v = args.next().expect("--steps requires a value");
                steps = parse_u64(&v) as usize;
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
            _ => {
                eprintln!("unknown flag: {flag}");
                usage();
                std::process::exit(2);
            }
        }
    }

    let rom =
        fs::read(&rom_path).unwrap_or_else(|e| panic!("failed to read ROM {rom_path}: {e}"));

    let cfg = if xochip_mode {
        Chip8Config::xo_chip()
    } else {
        Chip8Config::default()
    };
    let mut vm = Chip8::with_seed(cfg, seed);
    vm.load_rom(&rom);

    let trace = Trace::generate(&mut vm, steps, seed).expect("trace generation failed");

    println!("Executed {} steps", trace.rows.len());
    println!("Final PC: 0x{:04X}", trace.final_state.pc);
    println!("Final registers: {:?}", trace.final_state.v);

    if do_verify {
        verify_trace(&rom, &trace).expect("trace verification failed");
        println!("Native trace verification: OK");
    }

    if do_prove {
        #[cfg(feature = "stwo")]
        {
            use chip8_stwo_vm::prover::{prove_execution, verify_proof};
            use std::time::Instant;

            println!("\nGenerating ZK proof...");
            let start = Instant::now();
            let proof = prove_execution(&trace, &rom).expect("proof generation failed");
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
            println!("  - Proving speed: {} ({} steps/sec)", proving_freq_str, proving_freq_hz as u64);

            // Verify the proof
            let verify_start = Instant::now();
            verify_proof(&proof, &rom).expect("proof verification failed");
            let verify_time = verify_start.elapsed();
            println!("ZK proof verification: OK ({:.3}s)", verify_time.as_secs_f64());

            // Serialize and save proof
            let proof_bytes =
                bincode::serialize(&proof).expect("failed to serialize proof");
            fs::write(&proof_path, &proof_bytes)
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
}
