//! Game state AIR constraints module.
//!
//! This module provides columnar representation and constraints for worm state:
//! - Per-worm: position, velocity, health, team, alive, grounded, selected, facing
//! - Global: active worm, turn, phase, weapon, game over, wind
//!
//! Constraints ensure:
//! - Boolean fields are actually boolean
//! - Dead worms have zero health
//! - At most one worm selected at a time
//! - Team and phase values are in valid ranges

pub mod columns;
pub mod eval;
pub mod trace_gen;

pub use columns::{WORM_COUNT, NUM_COLUMNS};
pub use eval::GameStateEval;
pub use trace_gen::{generate_game_state_trace, GameState, WormState};
