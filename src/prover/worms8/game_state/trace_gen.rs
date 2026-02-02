//! Trace generation for game state columns.
//!
//! Populates game state columns from the WORMS-8 execution trace.

use crate::prover::worms8::columns::{bool_to_m31, u16_to_m31, u32_to_m31, u8_to_m31};
use crate::prover::worms8::types::M31;
use crate::worms8::state::Worms8State;
use crate::worms8::trace::{StepWitness, Trace as Worms8Trace};

use super::columns::{self, WORM_COUNT};

/// Worm state extracted from game state for trace generation.
#[derive(Debug, Clone, Default)]
pub struct WormState {
    pub x: u16,
    pub y: u16,
    pub vx: i16,
    pub vy: i16,
    pub health: u8,
    pub team: u8,
    pub alive: bool,
    pub grounded: bool,
    pub selected: bool,
    pub facing: bool, // false=left, true=right
}

/// Global game state for trace generation.
#[derive(Debug, Clone, Default)]
pub struct GameState {
    pub worms: [WormState; WORM_COUNT],
    pub active_worm_idx: u8,
    pub active_team: u8,
    pub turn_number: u32,
    pub phase: u8, // 0=Aim, 1=Fire, 2=Resolve
    pub selected_weapon: u8,
    pub aim_angle: u8,
    pub game_over: bool,
    pub winning_team: u8,
    pub wind_strength: u8,
    pub wind_direction: bool, // false=left, true=right
}

impl GameState {
    /// Create initial game state with default worm positions.
    pub fn initial() -> Self {
        let mut state = Self::default();

        // Initialize 6 worms (3 per team)
        for i in 0..WORM_COUNT {
            state.worms[i] = WormState {
                x: (50 + i as u16 * 40),
                y: 100,
                vx: 0,
                vy: 0,
                health: 100,
                team: (i / 3) as u8,
                alive: true,
                grounded: true,
                selected: i == 0, // First worm selected
                facing: i < 3,    // Team 0 faces right, team 1 faces left
            };
        }

        state.active_worm_idx = 0;
        state.active_team = 0;
        state.phase = 0; // Aim

        state
    }

    /// Extract game state from WORMS-8 VM state.
    /// This maps VM register values to game state.
    pub fn from_vm_state(vm_state: &Worms8State, step: &StepWitness) -> Self {
        let mut state = Self::initial();

        // Map VM state to game state
        // Convention: V0-V5 = worm health, V6 = active worm, V7 = phase
        for i in 0..6 {
            if i < vm_state.v.len() {
                state.worms[i].health = vm_state.v[i];
                state.worms[i].alive = vm_state.v[i] > 0;
            }
        }

        if vm_state.v.len() > 6 {
            state.active_worm_idx = vm_state.v[6].min(5);
            state.worms[state.active_worm_idx as usize].selected = true;
            // Deselect others
            for i in 0..WORM_COUNT {
                if i != state.active_worm_idx as usize {
                    state.worms[i].selected = false;
                }
            }
        }

        if vm_state.v.len() > 7 {
            state.phase = vm_state.v[7].min(2);
        }

        // Use turn number from step witness
        state.turn_number = step.turn_number;

        // Map X registers to worm positions if available
        for i in 0..4.min(vm_state.x.len()) {
            if i < WORM_COUNT {
                state.worms[i].x = vm_state.x[i];
            }
        }

        state
    }
}

/// Generate game state columns from a full trace.
pub fn generate_game_state_trace(
    trace: &Worms8Trace,
    log_size: u32,
) -> Vec<Vec<M31>> {
    let size = 1usize << log_size;
    let mut cols = vec![vec![M31::from(0); size]; columns::NUM_COLUMNS];

    // Fill rows from trace
    for (row_idx, step) in trace.steps.iter().enumerate() {
        if row_idx >= size {
            break;
        }
        let game_state = GameState::from_vm_state(&step.state_before, step);
        fill_game_state_row(&mut cols, row_idx, &game_state);
    }

    // Pad remaining rows with last state or initial state
    let last_state = if let Some(last_step) = trace.steps.last() {
        GameState::from_vm_state(&last_step.state_before, last_step)
    } else {
        GameState::initial()
    };

    for row_idx in trace.steps.len()..size {
        fill_game_state_row(&mut cols, row_idx, &last_state);
    }

    cols
}

/// Fill a single row with game state data.
fn fill_game_state_row(
    cols: &mut [Vec<M31>],
    row_idx: usize,
    state: &GameState,
) {
    // Per-worm columns
    for i in 0..WORM_COUNT {
        let worm = &state.worms[i];
        cols[columns::WORM_X[i]][row_idx] = u16_to_m31(worm.x);
        cols[columns::WORM_Y[i]][row_idx] = u16_to_m31(worm.y);
        cols[columns::WORM_VX[i]][row_idx] = u16_to_m31(worm.vx as u16);
        cols[columns::WORM_VY[i]][row_idx] = u16_to_m31(worm.vy as u16);
        cols[columns::WORM_HEALTH[i]][row_idx] = u8_to_m31(worm.health);
        cols[columns::WORM_TEAM[i]][row_idx] = u8_to_m31(worm.team);
        cols[columns::WORM_ALIVE[i]][row_idx] = bool_to_m31(worm.alive);
        cols[columns::WORM_GROUNDED[i]][row_idx] = bool_to_m31(worm.grounded);
        cols[columns::WORM_SELECTED[i]][row_idx] = bool_to_m31(worm.selected);
        cols[columns::WORM_FACING[i]][row_idx] = bool_to_m31(worm.facing);
    }

    // Global columns
    cols[columns::ACTIVE_WORM_IDX][row_idx] = u8_to_m31(state.active_worm_idx);
    cols[columns::ACTIVE_TEAM][row_idx] = u8_to_m31(state.active_team);
    cols[columns::TURN_NUMBER][row_idx] = u32_to_m31(state.turn_number);
    cols[columns::PHASE][row_idx] = u8_to_m31(state.phase);
    cols[columns::SELECTED_WEAPON][row_idx] = u8_to_m31(state.selected_weapon);
    cols[columns::AIM_ANGLE][row_idx] = u8_to_m31(state.aim_angle);
    cols[columns::GAME_OVER][row_idx] = bool_to_m31(state.game_over);
    cols[columns::WINNING_TEAM][row_idx] = u8_to_m31(state.winning_team);
    cols[columns::WIND_STRENGTH][row_idx] = u8_to_m31(state.wind_strength);
    cols[columns::WIND_DIRECTION][row_idx] = bool_to_m31(state.wind_direction);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_game_state() {
        let state = GameState::initial();

        // All 6 worms should be alive with 100 health
        for i in 0..WORM_COUNT {
            assert!(state.worms[i].alive);
            assert_eq!(state.worms[i].health, 100);
        }

        // Teams: 0,0,0,1,1,1
        assert_eq!(state.worms[0].team, 0);
        assert_eq!(state.worms[3].team, 1);

        // First worm selected
        assert!(state.worms[0].selected);
        for i in 1..WORM_COUNT {
            assert!(!state.worms[i].selected);
        }

        // Phase is Aim
        assert_eq!(state.phase, 0);
    }

    #[test]
    fn test_worm_state_default() {
        let worm = WormState::default();
        assert!(!worm.alive);
        assert_eq!(worm.health, 0);
    }
}
