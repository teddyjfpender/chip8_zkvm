//! Column definitions for game state AIR constraints.
//!
//! These columns track the state of all worms and global game state
//! for proving game logic correctness.

/// Number of worms in the game (2 teams × 3 worms).
pub const WORM_COUNT: usize = 6;

// Per-worm columns: 10 columns × 6 worms = 60 columns
// Layout: [worm0_cols][worm1_cols][worm2_cols][worm3_cols][worm4_cols][worm5_cols]

/// X position for each worm (16-bit, world coordinates).
pub const WORM_X: [usize; WORM_COUNT] = [0, 10, 20, 30, 40, 50];

/// Y position for each worm (16-bit, world coordinates).
pub const WORM_Y: [usize; WORM_COUNT] = [1, 11, 21, 31, 41, 51];

/// X velocity for each worm (signed 16-bit).
pub const WORM_VX: [usize; WORM_COUNT] = [2, 12, 22, 32, 42, 52];

/// Y velocity for each worm (signed 16-bit).
pub const WORM_VY: [usize; WORM_COUNT] = [3, 13, 23, 33, 43, 53];

/// Health for each worm (0-255, 0 means dead).
pub const WORM_HEALTH: [usize; WORM_COUNT] = [4, 14, 24, 34, 44, 54];

/// Team for each worm (0 or 1).
pub const WORM_TEAM: [usize; WORM_COUNT] = [5, 15, 25, 35, 45, 55];

/// Alive flag for each worm (0 = dead, 1 = alive).
pub const WORM_ALIVE: [usize; WORM_COUNT] = [6, 16, 26, 36, 46, 56];

/// Grounded flag for each worm (0 = airborne, 1 = on ground).
pub const WORM_GROUNDED: [usize; WORM_COUNT] = [7, 17, 27, 37, 47, 57];

/// Selected flag for each worm (0 = not selected, 1 = selected).
pub const WORM_SELECTED: [usize; WORM_COUNT] = [8, 18, 28, 38, 48, 58];

/// Facing direction for each worm (0 = left, 1 = right).
pub const WORM_FACING: [usize; WORM_COUNT] = [9, 19, 29, 39, 49, 59];

// Global game state columns: 10 columns (indices 60-69)

/// Index of the currently active worm (0-5).
pub const ACTIVE_WORM_IDX: usize = 60;

/// Currently active team (0 or 1).
pub const ACTIVE_TEAM: usize = 61;

/// Current turn number.
pub const TURN_NUMBER: usize = 62;

/// Current phase: 0=Aim, 1=Fire, 2=Resolve.
pub const PHASE: usize = 63;

/// Currently selected weapon index.
pub const SELECTED_WEAPON: usize = 64;

/// Aim angle (0-255 representing 0-360 degrees).
pub const AIM_ANGLE: usize = 65;

/// Game over flag (0 = in progress, 1 = game over).
pub const GAME_OVER: usize = 66;

/// Winning team (valid when game_over = 1).
pub const WINNING_TEAM: usize = 67;

/// Wind strength (affects projectiles).
pub const WIND_STRENGTH: usize = 68;

/// Wind direction (0 = left, 1 = right).
pub const WIND_DIRECTION: usize = 69;

/// Total number of game state columns.
pub const NUM_COLUMNS: usize = 70;

/// Phase constants.
pub mod phase {
    pub const AIM: u32 = 0;
    pub const FIRE: u32 = 1;
    pub const RESOLVE: u32 = 2;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_column_count() {
        // 10 columns per worm × 6 worms = 60, plus 10 global = 70
        assert_eq!(NUM_COLUMNS, 70);
    }

    #[test]
    fn test_worm_column_layout() {
        // Verify each worm's columns are spaced 10 apart
        for i in 0..WORM_COUNT {
            assert_eq!(WORM_X[i], i * 10);
            assert_eq!(WORM_Y[i], i * 10 + 1);
            assert_eq!(WORM_VX[i], i * 10 + 2);
            assert_eq!(WORM_VY[i], i * 10 + 3);
            assert_eq!(WORM_HEALTH[i], i * 10 + 4);
            assert_eq!(WORM_TEAM[i], i * 10 + 5);
            assert_eq!(WORM_ALIVE[i], i * 10 + 6);
            assert_eq!(WORM_GROUNDED[i], i * 10 + 7);
            assert_eq!(WORM_SELECTED[i], i * 10 + 8);
            assert_eq!(WORM_FACING[i], i * 10 + 9);
        }
    }

    #[test]
    fn test_global_columns_after_worm_columns() {
        // Global columns start at index 60 (after 6 worms × 10 columns)
        assert_eq!(ACTIVE_WORM_IDX, 60);
        assert_eq!(WIND_DIRECTION, 69);
    }
}
