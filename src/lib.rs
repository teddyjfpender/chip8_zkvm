//! CHIP-8 VM with a trace format and a deterministic trace verifier.
//!
//! The goal of this crate is to provide:
//! - A reasonably complete CHIP-8 interpreter.
//! - A trace (witness) format that records the *observable* side-effects of each step
//!   (memory ops, display ops, RNG byte, key state).
//! - A verifier that replays the trace and checks it is consistent with the CHIP-8
//!   semantics.
//!
//! In a real zkVM, the verifier logic would be expressed as AIR constraints. For
//! convenience, this crate also includes an *optional* (feature-gated) STWO AIR
//! scaffold in [`stwo_air`].

pub mod chip8;
pub mod trace;
pub mod verify;

#[cfg(feature = "stwo")]
pub mod stwo_air;
