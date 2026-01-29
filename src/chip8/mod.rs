//! CHIP-8 interpreter.

pub mod config;
pub mod display;
pub mod memory;
pub mod rng;
pub mod state;
pub mod instr;
pub mod vm;
pub mod witness;

pub use config::Chip8Config;
pub use instr::{decode, DecodedInstr};
pub use state::Chip8State;
pub use vm::{Chip8, StepOutcome};
pub use witness::{MemOp, MemOpKind, PixelOp, StepWitness};
