use std::env;
use std::fs;

use chip8_stwo_vm::chip8::{Chip8, Chip8Config};
use chip8_stwo_vm::trace::Trace;
use chip8_stwo_vm::verify::verify_trace;

fn usage() {
    eprintln!(
        "chip8-stwo-vm\n\nUSAGE:\n  chip8-stwo-vm run <rom.ch8> [--steps N] [--seed S] [--verify]\n\nNOTES:\n  - This binary runs a CHIP-8 ROM for N steps, generating a trace.\n  - If --verify is supplied, it replays the trace and checks it matches the ROM semantics.\n  - This is a native checker; STWO/AIR integration is feature-gated.\n"
    );
}

fn parse_u64(arg: &str) -> u64 {
    arg.parse::<u64>().unwrap_or_else(|_| panic!("invalid integer: {arg}"))
}

fn parse_u32(arg: &str) -> u32 {
    arg.parse::<u32>().unwrap_or_else(|_| panic!("invalid integer: {arg}"))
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
            "--verify" => {
                do_verify = true;
            }
            _ => {
                eprintln!("unknown flag: {flag}");
                usage();
                std::process::exit(2);
            }
        }
    }

    let rom = fs::read(&rom_path).unwrap_or_else(|e| panic!("failed to read ROM {rom_path}: {e}"));

    let cfg = Chip8Config::default();
    let mut vm = Chip8::with_seed(cfg, seed);
    vm.load_rom(&rom);

    let trace = Trace::generate(&mut vm, steps, seed).expect("trace generation failed");

    println!("Executed {} steps", trace.rows.len());
    println!("Final state: {:?}", trace.final_state);

    if do_verify {
        verify_trace(&rom, &trace).expect("trace verification failed");
        println!("Trace verification: OK");
    }
}
