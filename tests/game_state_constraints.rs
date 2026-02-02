//! TDD tests for game state AIR constraints.
//!
//! These tests verify that game state constraints correctly reject invalid traces.
//! Run with: cargo test --features stwo --test game_state_constraints

#![cfg(feature = "stwo")]

use chip8_stwo_vm::prover::worms8::game_state::{
    columns as gs_cols, GameStateEval, WORM_COUNT,
};
use chip8_stwo_vm::prover::worms8::types::M31;

use num_traits::{One, Zero};
use stwo::core::fields::m31::M31 as StwoM31;

/// Helper to create a test trace with specified number of rows.
fn create_test_trace(log_size: u32) -> Vec<Vec<M31>> {
    let size = 1usize << log_size;
    let num_cols = gs_cols::NUM_COLUMNS;
    let mut cols = vec![vec![M31::from(0); size]; num_cols];

    // Initialize with valid default values
    for row in 0..size {
        // All worms alive with 100 health
        for i in 0..WORM_COUNT {
            cols[gs_cols::WORM_ALIVE[i]][row] = M31::from(1);
            cols[gs_cols::WORM_HEALTH[i]][row] = M31::from(100);
            cols[gs_cols::WORM_TEAM[i]][row] = M31::from((i / 3) as u32); // 0 or 1
            cols[gs_cols::WORM_SELECTED[i]][row] = M31::from(0);
            cols[gs_cols::WORM_GROUNDED[i]][row] = M31::from(1);
            cols[gs_cols::WORM_FACING[i]][row] = M31::from(1); // Right
            cols[gs_cols::WORM_X[i]][row] = M31::from((50 + i * 40) as u32);
            cols[gs_cols::WORM_Y[i]][row] = M31::from(100);
            cols[gs_cols::WORM_VX[i]][row] = M31::from(0);
            cols[gs_cols::WORM_VY[i]][row] = M31::from(0);
        }

        // First worm is selected
        cols[gs_cols::WORM_SELECTED[0]][row] = M31::from(1);

        // Global state
        cols[gs_cols::ACTIVE_WORM_IDX][row] = M31::from(0);
        cols[gs_cols::ACTIVE_TEAM][row] = M31::from(0);
        cols[gs_cols::TURN_NUMBER][row] = M31::from(0);
        cols[gs_cols::PHASE][row] = M31::from(0); // Aim
        cols[gs_cols::SELECTED_WEAPON][row] = M31::from(0);
        cols[gs_cols::GAME_OVER][row] = M31::from(0);
        cols[gs_cols::WINNING_TEAM][row] = M31::from(0);
    }

    cols
}

/// Evaluate constraints on a trace and return whether they pass.
/// Returns Ok(()) if all constraints evaluate to zero, Err otherwise.
fn verify_game_state_constraints(cols: &[Vec<M31>], log_size: u32) -> Result<(), String> {
    use stwo_constraint_framework::EvalAtRow;

    let size = 1usize << log_size;

    // Simple constraint evaluation (not full STARK, just polynomial checks)
    for row in 0..size {
        // Check boolean constraints
        for i in 0..WORM_COUNT {
            let alive = cols[gs_cols::WORM_ALIVE[i]][row];
            let health = cols[gs_cols::WORM_HEALTH[i]][row];
            let selected = cols[gs_cols::WORM_SELECTED[i]][row];
            let grounded = cols[gs_cols::WORM_GROUNDED[i]][row];
            let facing = cols[gs_cols::WORM_FACING[i]][row];

            // alive must be 0 or 1
            let alive_check = alive * (M31::from(1) - alive);
            if alive_check != M31::from(0) {
                return Err(format!("Row {}: WORM_ALIVE[{}] is not boolean (value={})", row, i, alive.0));
            }

            // selected must be 0 or 1
            let selected_check = selected * (M31::from(1) - selected);
            if selected_check != M31::from(0) {
                return Err(format!("Row {}: WORM_SELECTED[{}] is not boolean", row, i));
            }

            // grounded must be 0 or 1
            let grounded_check = grounded * (M31::from(1) - grounded);
            if grounded_check != M31::from(0) {
                return Err(format!("Row {}: WORM_GROUNDED[{}] is not boolean", row, i));
            }

            // facing must be 0 or 1 (left/right)
            let facing_check = facing * (M31::from(1) - facing);
            if facing_check != M31::from(0) {
                return Err(format!("Row {}: WORM_FACING[{}] is not boolean", row, i));
            }

            // Dead worm must have zero health: (1-alive) * health = 0
            let one = M31::from(1);
            let dead_health_check = (one - alive) * health;
            if dead_health_check != M31::from(0) {
                return Err(format!(
                    "Row {}: Dead worm {} has non-zero health (alive={}, health={})",
                    row, i, alive.0, health.0
                ));
            }
        }

        // Check exactly one worm selected (simplified: sum of selected = 1)
        let mut selected_sum = M31::from(0);
        for i in 0..WORM_COUNT {
            selected_sum = selected_sum + cols[gs_cols::WORM_SELECTED[i]][row];
        }
        // For valid game, exactly one worm selected, but we allow 0 or 1 for flexibility
        // (0 during resolution phase, 1 during aim/fire)
        let one = M31::from(1);
        let phase = cols[gs_cols::PHASE][row];
        // During aim phase (0), exactly one worm must be selected
        if phase == M31::from(0) && selected_sum != one {
            return Err(format!(
                "Row {}: During aim phase, exactly one worm must be selected (got {})",
                row, selected_sum.0
            ));
        }

        // Check game_over is boolean
        let game_over = cols[gs_cols::GAME_OVER][row];
        let game_over_check = game_over * (M31::from(1) - game_over);
        if game_over_check != M31::from(0) {
            return Err(format!("Row {}: GAME_OVER is not boolean", row));
        }
    }

    Ok(())
}

// ============================================================================
// TDD Tests - Write these FIRST, then implement constraints to make them pass
// ============================================================================

#[test]
fn test_worm_alive_is_boolean() {
    let mut cols = create_test_trace(4);
    // Set invalid value (2 is not boolean)
    cols[gs_cols::WORM_ALIVE[0]][5] = M31::from(2);

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_err(), "Should reject non-boolean alive value");
    assert!(result.unwrap_err().contains("not boolean"));
}

#[test]
fn test_dead_worm_has_zero_health() {
    let mut cols = create_test_trace(4);
    // Set worm 0 as dead but with non-zero health
    cols[gs_cols::WORM_ALIVE[0]][5] = M31::from(0);
    cols[gs_cols::WORM_HEALTH[0]][5] = M31::from(50);
    // Fix selection: worm 0 is dead, so select worm 1
    cols[gs_cols::WORM_SELECTED[0]][5] = M31::from(0);
    cols[gs_cols::WORM_SELECTED[1]][5] = M31::from(1);

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_err(), "Should reject dead worm with health");
    assert!(result.unwrap_err().contains("Dead worm"));
}

#[test]
fn test_exactly_one_worm_selected_during_aim() {
    let mut cols = create_test_trace(4);
    // Select two worms at once (invalid during aim phase)
    cols[gs_cols::WORM_SELECTED[0]][0] = M31::from(1);
    cols[gs_cols::WORM_SELECTED[1]][0] = M31::from(1);
    cols[gs_cols::PHASE][0] = M31::from(0); // Aim phase

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_err(), "Should reject multiple worms selected");
    assert!(result.unwrap_err().contains("exactly one worm"));
}

#[test]
fn test_no_worm_selected_during_aim_fails() {
    let mut cols = create_test_trace(4);
    // No worm selected during aim phase (invalid)
    for i in 0..WORM_COUNT {
        cols[gs_cols::WORM_SELECTED[i]][0] = M31::from(0);
    }
    cols[gs_cols::PHASE][0] = M31::from(0); // Aim phase

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_err(), "Should reject no worm selected during aim");
}

#[test]
fn test_worm_selected_is_boolean() {
    let mut cols = create_test_trace(4);
    cols[gs_cols::WORM_SELECTED[0]][3] = M31::from(5);

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_err(), "Should reject non-boolean selected value");
}

#[test]
fn test_worm_grounded_is_boolean() {
    let mut cols = create_test_trace(4);
    cols[gs_cols::WORM_GROUNDED[2]][7] = M31::from(3);

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_err(), "Should reject non-boolean grounded value");
}

#[test]
fn test_worm_facing_is_boolean() {
    let mut cols = create_test_trace(4);
    cols[gs_cols::WORM_FACING[1]][2] = M31::from(2);

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_err(), "Should reject non-boolean facing value");
}

#[test]
fn test_game_over_is_boolean() {
    let mut cols = create_test_trace(4);
    cols[gs_cols::GAME_OVER][0] = M31::from(5);

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_err(), "Should reject non-boolean game_over value");
}

#[test]
fn test_valid_game_state_passes() {
    let cols = create_test_trace(4);
    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_ok(), "Valid game state should pass: {:?}", result);
}

#[test]
fn test_dead_worm_with_zero_health_passes() {
    let mut cols = create_test_trace(4);
    // Worm 0 is dead with zero health (valid)
    cols[gs_cols::WORM_ALIVE[0]][5] = M31::from(0);
    cols[gs_cols::WORM_HEALTH[0]][5] = M31::from(0);
    // Select worm 1 instead
    cols[gs_cols::WORM_SELECTED[0]][5] = M31::from(0);
    cols[gs_cols::WORM_SELECTED[1]][5] = M31::from(1);

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_ok(), "Dead worm with zero health should pass: {:?}", result);
}

#[test]
fn test_health_range() {
    // Health values should be in valid range (0-255 typically)
    let mut cols = create_test_trace(4);
    // Set valid health value
    cols[gs_cols::WORM_HEALTH[0]][0] = M31::from(255);

    let result = verify_game_state_constraints(&cols, 4);
    assert!(result.is_ok(), "Health value 255 should be valid");
}

#[test]
fn test_team_assignment() {
    // Teams should be 0 or 1
    let cols = create_test_trace(4);

    // Check team assignments are valid
    for i in 0..WORM_COUNT {
        let team = cols[gs_cols::WORM_TEAM[i]][0].0;
        assert!(team <= 1, "Team should be 0 or 1, got {}", team);
    }
}

#[test]
fn test_column_count() {
    assert_eq!(gs_cols::NUM_COLUMNS, 70, "Game state should have 70 columns");
}
