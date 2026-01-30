//! CHIP-8 VM with STWO-based zero-knowledge proof generation and verification.
//!
//! This crate provides:
//! - A complete CHIP-8 interpreter (`chip8` module)
//! - Execution trace generation (`trace` module)
//! - Native trace verification (`verify` module)
//! - STWO-based ZK proving system (`prover` module, feature-gated)
//!
//! # Architecture
//!
//! The proving system follows the stark-v pattern:
//! 1. Execute CHIP-8 program and record trace
//! 2. Convert trace to columnar format
//! 3. Define AIR constraints for each instruction
//! 4. Use LogUp for memory/display consistency
//! 5. Generate STARK proof via STWO
//!
//! # Example
//!
//! ```ignore
//! use chip8_stwo_vm::chip8::{Chip8, Chip8Config};
//! use chip8_stwo_vm::trace::Trace;
//! use chip8_stwo_vm::prover::{prove_execution, verify_proof};
//!
//! // Load and execute ROM
//! let rom = std::fs::read("program.ch8").unwrap();
//! let mut vm = Chip8::with_seed(Chip8Config::default(), 12345);
//! vm.load_rom(&rom);
//!
//! // Generate trace
//! let trace = Trace::generate(&mut vm, 1000, 12345).unwrap();
//!
//! // Generate proof
//! let proof = prove_execution(&trace, &rom).unwrap();
//!
//! // Verify proof
//! verify_proof(&proof, &rom).unwrap();
//! ```

// Nightly features required for STWO prover
#![cfg_attr(feature = "stwo", feature(portable_simd))]

pub mod chip8;
pub mod trace;
pub mod verify;

#[cfg(feature = "stwo")]
pub mod prover;

#[cfg(feature = "ui")]
pub mod ui;

#[cfg(test)]
mod tests;
