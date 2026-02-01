//! Pre-compiled WORMS-8 Game Bytecode
//!
//! This module provides the game ROM as assembled bytecode for use
//! with the WORMS-8 VM and prover.

use super::{assemble, AssemblerError};

/// The main game source code
pub const MAIN_SOURCE: &str = include_str!("main.w8s");

/// Assemble the complete game ROM
pub fn assemble_game() -> Result<Vec<u8>, AssemblerError> {
    assemble(MAIN_SOURCE)
}

/// Get the pre-assembled game ROM
///
/// This returns a cached/pre-compiled version for production use.
/// Use `assemble_game()` during development for fresh assembly.
pub fn game_rom() -> Vec<u8> {
    assemble_game().expect("Game assembly should not fail")
}

/// Game entry points
pub mod entry_points {
    /// Main entry point (start of execution)
    pub const ENTRY: u32 = 0x200;

    /// Main loop address
    pub const MAIN_LOOP: u32 = 0x200 + 8; // After CALL init_game; JP main_loop
}

/// Memory addresses for runtime inspection/modification
pub mod addresses {
    pub use super::super::layout::*;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_game_assembles() {
        let rom = assemble_game().expect("Game should assemble");

        // Should produce non-empty output
        assert!(!rom.is_empty(), "ROM should not be empty");

        // ROM should start at 0x200, so it should be at least a few hundred bytes
        assert!(rom.len() > 100, "ROM should be substantial: got {} bytes", rom.len());

        // First instruction should be CALL init_game (2NNN opcode)
        // The high nibble of a CALL instruction is 0x2
        assert_eq!(rom[0] >> 4, 0x2, "First instruction should be CALL");

        println!("Game ROM assembled: {} bytes", rom.len());
    }

    #[test]
    fn test_game_rom_deterministic() {
        let rom1 = game_rom();
        let rom2 = game_rom();

        assert_eq!(rom1, rom2, "ROM assembly should be deterministic");
    }

    #[test]
    fn test_entry_points_valid() {
        let rom = game_rom();

        // Entry should be within ROM
        assert!(entry_points::ENTRY >= 0x200);

        // Main loop should be reachable
        assert!(entry_points::MAIN_LOOP >= entry_points::ENTRY);
        assert!((entry_points::MAIN_LOOP - 0x200) as usize <= rom.len());
    }
}
