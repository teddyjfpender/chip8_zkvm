//! WORMS-8 Virtual Machine - Extended CHIP-8 for Worms-style gameplay.
//!
//! WORMS-8 is a custom virtual machine that extends the classic CHIP-8 instruction set
//! with features specifically designed for turn-based artillery games like Worms.
//!
//! # Architecture Overview
//!
//! ## Display System
//! - **Resolution**: 320×200 pixels (vs CHIP-8's 64×32)
//! - **Colors**: 256-color indexed palette (vs CHIP-8's 1-bit)
//! - **Memory-mapped**: Display buffer at 0x10000-0x1F9FF (64KB)
//!
//! ## Memory Map
//! | Address Range     | Size   | Description                    |
//! |-------------------|--------|--------------------------------|
//! | 0x0000-0x01FF     | 512B   | Reserved (fonts, system)       |
//! | 0x0200-0x0FFF     | 3.5KB  | Program ROM                    |
//! | 0x1000-0x0FFFF    | 60KB   | Extended RAM                   |
//! | 0x10000-0x1F9FF   | 64KB   | Display buffer                 |
//! | 0x1FA00-0x1FFFF   | 1.5KB  | Sprite/palette data            |
//!
//! ## Registers
//! - **V0-VF**: 16 8-bit general-purpose registers (CHIP-8 compatible)
//! - **X0-X3**: 4 16-bit extended registers for physics/coordinates
//! - **ACC**: 16-bit accumulator for math operations
//! - **FLAGS**: Status register (carry, zero, negative, overflow)
//! - **I**: 32-bit address register (extended from CHIP-8's 16-bit)
//!
//! # Instruction Set Extensions
//!
//! WORMS-8 uses the `F0XX` opcode range for extended instructions, with a 16-bit
//! parameter word following the opcode (making them 4-byte instructions).
//!
//! ## Display Operations (F00X)
//! - `F000`: CLS256 - Clear display to specified color
//! - `F001`: SETPAL - Set palette entry from memory
//! - `F002`: PSET - Set pixel at coordinates
//! - `F003`: PGET - Get pixel color at coordinates
//! - `F004`: LINE - Draw line between two points
//! - `F005`: CIRCLE - Draw circle outline
//! - `F006`: FILL - Flood fill from point
//! - `F007`: BLIT - Copy sprite from memory
//! - `F008`: RECT - Draw filled rectangle
//!
//! ## Terrain Operations (F01X)
//! - `F010`: EXPLODE - Create circular explosion, destroy terrain
//! - `F011`: COLLAPSE - Apply gravity to terrain column
//! - `F012`: TSAMPLE - Sample terrain solid/air at point
//! - `F013`: TLINE - Check line-of-sight through terrain
//!
//! ## Physics Operations (F02X)
//! - `F020`: SETVEL - Set velocity registers
//! - `F021`: ADDVEL - Add to velocity (gravity, wind)
//! - `F022`: STEP - Apply velocity and check collision
//! - `F023`: BOUNCE - Reflect velocity with elasticity
//!
//! ## Math Operations (F03X)
//! - `F030`: ADD16 - 16-bit addition
//! - `F031`: SUB16 - 16-bit subtraction
//! - `F032`: MUL8 - 8×8 → 16-bit multiplication
//! - `F033`: DIV16 - 16÷8 division with remainder
//! - `F034`: SIN - Sine lookup (256 = 1.0)
//! - `F035`: COS - Cosine lookup (256 = 1.0)
//! - `F036`: LDXACC - Load X register from ACC
//! - `F037`: STXACC - Store X register to ACC
//! - `F038`: LDX16 - Load X register from V pair
//! - `F039`: STX16 - Store X register to V pair
//!
//! # Game Components
//!
//! The crate includes a complete turn-based game framework:
//!
//! - **[`game::Game`]**: Main game state machine with phases (Setup, Aiming, Firing, etc.)
//! - **[`terrain::Terrain`]**: Procedural terrain with destruction and collapse physics
//! - **[`worm::Worm`]**: Player entities with health, movement, and aiming
//! - **[`weapons::WeaponType`]**: Arsenal including Bazooka, Grenade, Shotgun, etc.
//! - **[`weapons::ProjectileManager`]**: Projectile physics with wind and gravity
//!
//! # Example: Running a Game
//!
//! ```ignore
//! use chip8_stwo_vm::worms8::game::Game;
//! use chip8_stwo_vm::worms8::game::GameInput;
//!
//! // Create a 2-team game with 3 worms each
//! let mut game = Game::new(2, 3, 0xDEADBEEF);
//!
//! // Start the game
//! game.start();
//!
//! // Game loop
//! loop {
//!     // Handle input based on current phase
//!     match game.phase {
//!         GamePhase::Aiming => {
//!             game.handle_input(GameInput::AimUp);
//!             game.handle_input(GameInput::Fire);
//!         }
//!         GamePhase::GameOver => break,
//!         _ => {}
//!     }
//!
//!     game.update();
//! }
//!
//! if let Some(winner) = game.winner {
//!     println!("Team {} wins!", winner);
//! }
//! ```
//!
//! # Interactive Play
//!
//! For interactive play with graphics, use the `worms8_ui` module (requires `ui` feature):
//!
//! ```bash
//! cargo run --features ui -- play-worms8 --teams 2 --worms 3
//! ```
//!
//! # Zero-Knowledge Proving
//!
//! WORMS-8 execution can be proven using the STWO prover (requires `stwo` feature):
//!
//! ```bash
//! cargo run --features stwo -- worms8 game.w8 --steps 1000 --prove
//! ```
//!
//! The prover generates a STARK proof of correct execution, enabling trustless
//! verification of game outcomes.

pub mod state;
pub mod memory;
pub mod display;
pub mod opcodes;
pub mod terrain;
pub mod worm;
pub mod weapons;
pub mod game;
pub mod trace;
pub mod vm;
pub mod asm;

#[cfg(test)]
mod weapons_tdd;

pub use state::Worms8State;
pub use memory::Memory;
pub use display::Display;
pub use terrain::{CrateSpawner, CrateType, Material, SupplyCrate, Terrain, TerrainConfig, TerrainTheme};
pub use worm::{Direction, Worm, WormState, WormTeams};
pub use weapons::{Projectile, ProjectileManager, Tracer, WeaponType};
pub use game::{Camera, Game, GameInput, GamePhase, TeamAmmo};
pub use trace::{DisplayOp, MemOp, StepWitness, TerrainOp, Trace, TraceStats};
pub use vm::{Worms8, StepOutcome};
