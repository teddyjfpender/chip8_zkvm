//! WORMS-8 Assembler and Game Bytecode
//!
//! This module provides:
//! - An assembler for WORMS-8 programs
//! - Pre-compiled game bytecode
//! - Epoch management for incremental proving

mod assembler;
mod epoch;
pub mod game;
#[cfg(test)]
mod vm_integration;

pub use assembler::{Assembler, AssemblerError, assemble};
pub use epoch::{Epoch, EpochManager, EpochConfig};
pub use game::{assemble_game, game_rom};

/// Memory layout constants for WORMS-8 games
pub mod layout {
    /// Start of game ROM
    pub const ROM_START: u32 = 0x0200;
    /// End of game ROM
    pub const ROM_END: u32 = 0x0FFF;

    /// Game state base address
    pub const STATE_BASE: u32 = 0x1000;
    /// Game phase offset
    pub const STATE_PHASE: u32 = 0x1000;
    /// Current team offset
    pub const STATE_TEAM: u32 = 0x1002;
    /// Current worm index
    pub const STATE_WORM_IDX: u32 = 0x1004;
    /// Turn timer
    pub const STATE_TIMER: u32 = 0x1006;
    /// Turn number
    pub const STATE_TURN: u32 = 0x1008;
    /// Wind strength (signed i16)
    pub const STATE_WIND: u32 = 0x100A;
    /// Selected weapon
    pub const STATE_WEAPON: u32 = 0x100C;
    /// Fire power
    pub const STATE_POWER: u32 = 0x100E;
    /// Winner team (-1 = none)
    pub const STATE_WINNER: u32 = 0x1010;
    /// RNG state
    pub const STATE_RNG: u32 = 0x1012;

    /// Worm array base (16 worms × 32 bytes)
    pub const WORMS_BASE: u32 = 0x1100;
    /// Bytes per worm
    pub const WORM_SIZE: u32 = 32;
    /// Max worms
    pub const MAX_WORMS: u32 = 16;

    /// Projectile array base (8 projectiles × 24 bytes)
    pub const PROJECTILES_BASE: u32 = 0x1300;
    /// Bytes per projectile
    pub const PROJECTILE_SIZE: u32 = 24;
    /// Max projectiles
    pub const MAX_PROJECTILES: u32 = 8;

    /// Team ammo array (4 teams × 16 weapons)
    pub const AMMO_BASE: u32 = 0x1400;

    /// Input buffer base
    pub const INPUT_BASE: u32 = 0x2000;
    /// Scratch memory base
    pub const SCRATCH_BASE: u32 = 0x3000;
    /// Terrain data base
    pub const TERRAIN_BASE: u32 = 0x4000;
}

/// Worm struct offsets within WORM_SIZE bytes
pub mod worm_offset {
    pub const X: u32 = 0;
    pub const Y: u32 = 2;
    pub const VX: u32 = 4;
    pub const VY: u32 = 6;
    pub const TEAM: u32 = 8;
    pub const HEALTH: u32 = 9;
    pub const STATE: u32 = 10;
    pub const FACING: u32 = 11;
    pub const AIM: u32 = 12;
}

/// Projectile struct offsets
pub mod projectile_offset {
    pub const X: u32 = 0;
    pub const Y: u32 = 2;
    pub const VX: u32 = 4;
    pub const VY: u32 = 6;
    pub const FUSE: u32 = 8;
    pub const WEAPON: u32 = 10;
    pub const ACTIVE: u32 = 11;
    pub const TEAM: u32 = 12;
}

/// Game phase values
pub mod phase {
    pub const SETUP: u16 = 0;
    pub const AIMING: u16 = 1;
    pub const FIRING: u16 = 2;
    pub const RESOLVING: u16 = 3;
    pub const NEXT_TURN: u16 = 4;
    pub const GAME_OVER: u16 = 5;
}

/// Weapon type values
pub mod weapon {
    pub const BAZOOKA: u8 = 0;
    pub const GRENADE: u8 = 1;
    pub const DYNAMITE: u8 = 2;
    pub const CLUSTER_BOMB: u8 = 3;
    pub const SHOTGUN: u8 = 4;
    pub const UZI: u8 = 5;
    pub const AIRSTRIKE: u8 = 6;
    pub const BLOWTORCH: u8 = 7;
    pub const DRILL: u8 = 8;
    pub const TELEPORT: u8 = 9;
}
