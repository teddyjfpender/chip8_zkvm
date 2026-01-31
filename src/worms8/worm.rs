//! WORMS-8 Worm Entity - Player characters with physics and state machine.
//!
//! Worms are the player-controlled entities in the game. Each worm has health,
//! can move, aim, jump, and take damage from weapons and environmental hazards.
//!
//! # Worm State Machine
//!
//! ```text
//!              ┌──────────────┐
//!              │    Idle      │ ←─── Starting state
//!              └──────┬───────┘
//!                     │ walk/jump/ground disappears
//!        ┌────────────┼────────────┐
//!        ▼            ▼            ▼
//! ┌──────────┐  ┌──────────┐  ┌──────────┐
//! │ Walking  │  │ Jumping  │  │ Falling  │
//! └──────────┘  └────┬─────┘  └────┬─────┘
//!                    │             │
//!                    │ vy > 0      │ land
//!                    ▼             ▼
//!              ┌──────────┐  ┌──────────┐
//!              │ Falling  │──│  Idle    │
//!              └────┬─────┘  └──────────┘
//!                   │
//!                   │ water
//!                   ▼
//!              ┌──────────┐
//!              │ Drowning │──► Dead
//!              └──────────┘
//! ```
//!
//! # Movement Physics
//!
//! ## Walking
//!
//! Worms can walk along terrain and climb small obstacles:
//!
//! - Walk speed: 1 pixel/frame
//! - Max climb height: 4 pixels (steps)
//! - Cannot walk through walls
//!
//! ## Jumping
//!
//! Jumps have both vertical and horizontal velocity:
//!
//! ```text
//! vy = -power (upward)
//! vx = facing_direction × (power / 2)
//! ```
//!
//! ## Falling
//!
//! - Gravity: +1 vy per frame
//! - Terminal velocity: 8 pixels/frame
//! - Fall damage threshold: 30 pixels
//! - Fall damage: 2 HP per pixel beyond threshold
//!
//! # Health System
//!
//! | Event              | Damage                        |
//! |--------------------|-------------------------------|
//! | Weapon hit         | Weapon damage × distance_falloff |
//! | Fall damage        | (fall_distance - 30) × 2      |
//! | Drowning           | 1 HP per frame                |
//! | Max health         | 100 HP                        |
//!
//! # Aiming
//!
//! Worms can aim in the upper hemisphere (0-128 in angle units):
//!
//! ```text
//! Angle 0:   Horizontal (facing direction)
//! Angle 64:  Straight up
//! Angle 128: Horizontal (opposite direction, clamped)
//! ```
//!
//! The muzzle position (where projectiles spawn) is 8 pixels from the worm's
//! center in the aim direction.
//!
//! # Teams
//!
//! Worms are organized into teams via [`WormTeams`]:
//!
//! ```
//! use chip8_stwo_vm::worms8::worm::WormTeams;
//!
//! let mut teams = WormTeams::new(2, 3); // 2 teams, 3 worms each
//!
//! // Add worms at positions
//! teams.add_worm(50, 100, 0);  // Team 0
//! teams.add_worm(100, 100, 0);
//! teams.add_worm(150, 100, 0);
//! teams.add_worm(200, 100, 1); // Team 1
//! teams.add_worm(250, 100, 1);
//! teams.add_worm(300, 100, 1);
//!
//! // Check game state
//! assert_eq!(teams.alive_count(0), 3);
//! assert!(teams.winning_team().is_none()); // Both teams alive
//! ```
//!
//! # Rendering
//!
//! Each team has a distinct color from the palette (indices 176-191):
//!
//! | Team | Color  | Palette Range |
//! |------|--------|---------------|
//! | 0    | Pink   | 176-179       |
//! | 1    | Blue   | 180-183       |
//! | 2    | Green  | 184-187       |
//! | 3    | Yellow | 188-191       |
//!
//! # Explosion Interaction
//!
//! When an explosion occurs, all worms in range are affected:
//!
//! ```
//! use chip8_stwo_vm::worms8::worm::WormTeams;
//!
//! let mut teams = WormTeams::new(2, 2);
//! teams.add_worm(100, 100, 0);
//! teams.add_worm(120, 100, 1);
//!
//! // Apply explosion at (110, 100) with radius 30, damage 50, knockback 10
//! teams.apply_explosion(110, 100, 30, 50, 10);
//!
//! // Both worms took damage (distance-based falloff)
//! assert!(teams.worms[0].health < 100);
//! assert!(teams.worms[1].health < 100);
//! ```

use super::terrain::Terrain;
#[cfg(test)]
use super::terrain::Material;

/// Worm width in pixels.
pub const WORM_WIDTH: u16 = 8;
/// Worm height in pixels.
pub const WORM_HEIGHT: u16 = 10;
/// Maximum step height a worm can climb.
pub const MAX_CLIMB_HEIGHT: u16 = 4;
/// Fall damage threshold (pixels fallen before damage).
pub const FALL_DAMAGE_THRESHOLD: u16 = 30;
/// Fall damage per pixel above threshold.
pub const FALL_DAMAGE_PER_PIXEL: u8 = 2;
/// Water level Y position (from bottom).
pub const WATER_LEVEL: u16 = 15;

/// Worm facing direction.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum Direction {
    #[default]
    Right,
    Left,
}

impl Direction {
    /// Get the X movement delta for this direction.
    pub fn dx(self) -> i16 {
        match self {
            Direction::Right => 1,
            Direction::Left => -1,
        }
    }

    /// Flip to opposite direction.
    pub fn flip(self) -> Self {
        match self {
            Direction::Right => Direction::Left,
            Direction::Left => Direction::Right,
        }
    }
}

/// Worm state machine.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum WormState {
    #[default]
    Idle,
    Walking,
    Jumping,
    Falling,
    Firing,
    Damaged,
    Drowning,
    Dead,
}

impl WormState {
    /// Check if worm can receive input.
    pub fn can_act(self) -> bool {
        matches!(self, WormState::Idle | WormState::Walking)
    }

    /// Check if worm can be damaged.
    pub fn can_be_damaged(self) -> bool {
        !matches!(self, WormState::Dead | WormState::Drowning)
    }
}

/// Worm entity.
#[derive(Clone, Debug)]
pub struct Worm {
    /// X position (left edge).
    pub x: i16,
    /// Y position (top edge).
    pub y: i16,
    /// Facing direction.
    pub facing: Direction,
    /// Current state.
    pub state: WormState,
    /// Health points (0-100).
    pub health: u8,
    /// Team ID (0-3).
    pub team: u8,
    /// Worm name/ID within team.
    pub id: u8,
    /// Velocity X (for jumping/knockback).
    pub vx: i16,
    /// Velocity Y (for jumping/falling).
    pub vy: i16,
    /// Fall distance accumulated.
    pub fall_distance: u16,
    /// Animation frame.
    pub anim_frame: u8,
    /// Aim angle (0-255, 64=up, 192=down).
    pub aim_angle: u8,
}

impl Default for Worm {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            facing: Direction::Right,
            state: WormState::Idle,
            health: 100,
            team: 0,
            id: 0,
            vx: 0,
            vy: 0,
            fall_distance: 0,
            anim_frame: 0,
            aim_angle: 64, // Pointing up
        }
    }
}

impl Worm {
    /// Create a new worm at the given position.
    pub fn new(x: i16, y: i16, team: u8, id: u8) -> Self {
        Self {
            x,
            y,
            team,
            id,
            ..Default::default()
        }
    }

    /// Check if the worm is alive.
    pub fn is_alive(&self) -> bool {
        self.health > 0 && self.state != WormState::Dead
    }

    /// Get the worm's bounding box (x, y, width, height).
    pub fn bounds(&self) -> (i16, i16, u16, u16) {
        (self.x, self.y, WORM_WIDTH, WORM_HEIGHT)
    }

    /// Get the center position of the worm.
    pub fn center(&self) -> (i16, i16) {
        (self.x + WORM_WIDTH as i16 / 2, self.y + WORM_HEIGHT as i16 / 2)
    }

    /// Get the position where projectiles spawn from.
    pub fn muzzle_position(&self) -> (i16, i16) {
        let (cx, cy) = self.center();
        let angle_rad = (self.aim_angle as f32) * std::f32::consts::PI * 2.0 / 256.0;
        let dx = (angle_rad.cos() * 8.0) as i16;
        let dy = (angle_rad.sin() * 8.0) as i16;

        match self.facing {
            Direction::Right => (cx + dx, cy - dy),
            Direction::Left => (cx - dx, cy - dy),
        }
    }

    /// Apply damage to the worm.
    pub fn damage(&mut self, amount: u8) {
        if !self.state.can_be_damaged() {
            return;
        }

        self.health = self.health.saturating_sub(amount);
        if self.health == 0 {
            self.state = WormState::Dead;
        } else {
            self.state = WormState::Damaged;
        }
    }

    /// Heal the worm.
    pub fn heal(&mut self, amount: u8) {
        if self.is_alive() {
            self.health = self.health.saturating_add(amount).min(100);
        }
    }

    /// Start walking in a direction.
    pub fn walk(&mut self, dir: Direction) {
        if self.state.can_act() {
            self.facing = dir;
            self.state = WormState::Walking;
        }
    }

    /// Stop walking.
    pub fn stop(&mut self) {
        if self.state == WormState::Walking {
            self.state = WormState::Idle;
        }
    }

    /// Start a jump.
    pub fn jump(&mut self, power: i16) {
        if self.state.can_act() {
            self.vy = -power;
            self.vx = self.facing.dx() * (power / 2);
            self.state = WormState::Jumping;
        }
    }

    /// Adjust aim angle.
    /// Allows full 180-degree arc: 0 (forward) through 64 (up) through 128 (backward)
    /// and 0 (forward) through 192 (down) through 128 (backward).
    pub fn adjust_aim(&mut self, delta: i8) {
        let new_angle = (self.aim_angle as i16 + delta as i16).rem_euclid(256) as u8;
        self.aim_angle = new_angle;
        // No clamping - allow full 360 degree aiming
    }

    /// Update worm physics for one frame.
    pub fn update(&mut self, terrain: &Terrain) {
        match self.state {
            WormState::Idle => {
                // Check if ground disappeared (start falling)
                if !self.on_ground(terrain) {
                    self.state = WormState::Falling;
                    self.fall_distance = 0;
                }
            }

            WormState::Walking => {
                self.try_walk_step(terrain);

                // Check if walked off edge
                if !self.on_ground(terrain) {
                    self.state = WormState::Falling;
                    self.fall_distance = 0;
                }
            }

            WormState::Jumping => {
                self.apply_velocity(terrain);

                // Transition to falling when moving down
                if self.vy > 0 {
                    self.state = WormState::Falling;
                }
            }

            WormState::Falling => {
                // Apply gravity
                self.vy = (self.vy + 1).min(8); // Terminal velocity

                let old_y = self.y;
                self.apply_velocity(terrain);
                let fallen = (self.y - old_y).max(0) as u16;
                self.fall_distance += fallen;

                // Check for landing
                if self.on_ground(terrain) {
                    self.land();
                }

                // Check for drowning
                if self.y + WORM_HEIGHT as i16 > (terrain.height as i16 - WATER_LEVEL as i16) {
                    self.state = WormState::Drowning;
                }
            }

            WormState::Damaged => {
                // Knockback physics
                self.apply_velocity(terrain);
                self.vx = self.vx * 9 / 10; // Friction
                self.vy += 1; // Gravity

                if self.vx.abs() < 1 && self.on_ground(terrain) {
                    self.state = WormState::Idle;
                }
            }

            WormState::Drowning => {
                // Sink slowly
                self.y += 1;
                self.health = self.health.saturating_sub(1);
                if self.health == 0 {
                    self.state = WormState::Dead;
                }
            }

            WormState::Dead | WormState::Firing => {
                // No physics update
            }
        }

        // Animation
        self.anim_frame = self.anim_frame.wrapping_add(1);
    }

    /// Check if worm is standing on solid ground.
    fn on_ground(&self, terrain: &Terrain) -> bool {
        let foot_y = self.y + WORM_HEIGHT as i16;
        if foot_y < 0 || foot_y >= terrain.height as i16 {
            return false;
        }

        // Check if any pixel under the worm is solid
        for dx in 0..WORM_WIDTH as i16 {
            let px = self.x + dx;
            if px >= 0 && px < terrain.width as i16 {
                if terrain.is_solid(px as usize, foot_y as usize) {
                    return true;
                }
            }
        }
        false
    }

    /// Try to walk one step, climbing if necessary.
    fn try_walk_step(&mut self, terrain: &Terrain) {
        let new_x = self.x + self.facing.dx();

        // Check if we can walk directly
        if self.can_stand_at(new_x, self.y, terrain) {
            self.x = new_x;
            return;
        }

        // Try climbing up to MAX_CLIMB_HEIGHT
        for climb in 1..=MAX_CLIMB_HEIGHT as i16 {
            let climb_y = self.y - climb;
            if self.can_stand_at(new_x, climb_y, terrain) {
                self.x = new_x;
                self.y = climb_y;
                return;
            }
        }

        // Can't move - hit a wall
    }

    /// Check if worm can stand at given position.
    fn can_stand_at(&self, x: i16, y: i16, terrain: &Terrain) -> bool {
        // Check body doesn't overlap terrain
        for dy in 0..WORM_HEIGHT as i16 {
            for dx in 0..WORM_WIDTH as i16 {
                let px = x + dx;
                let py = y + dy;
                if px < 0 || py < 0 {
                    continue;
                }
                if px >= terrain.width as i16 || py >= terrain.height as i16 {
                    continue;
                }
                if terrain.is_solid(px as usize, py as usize) {
                    return false;
                }
            }
        }

        // Check there's ground below
        let foot_y = y + WORM_HEIGHT as i16;
        if foot_y >= terrain.height as i16 {
            return false;
        }

        for dx in 0..WORM_WIDTH as i16 {
            let px = x + dx;
            if px >= 0 && px < terrain.width as i16 {
                if terrain.is_solid(px as usize, foot_y as usize) {
                    return true;
                }
            }
        }
        false
    }

    /// Apply current velocity and handle collisions.
    fn apply_velocity(&mut self, terrain: &Terrain) {
        // Move X
        if self.vx != 0 {
            let new_x = self.x + self.vx;
            if self.can_move_to(new_x, self.y, terrain) {
                self.x = new_x;
            } else {
                self.vx = 0;
            }
        }

        // Move Y
        if self.vy != 0 {
            let new_y = self.y + self.vy;
            if self.can_move_to(self.x, new_y, terrain) {
                self.y = new_y;
            } else {
                self.vy = 0;
            }
        }
    }

    /// Check if worm can move to position (no terrain collision).
    fn can_move_to(&self, x: i16, y: i16, terrain: &Terrain) -> bool {
        for dy in 0..WORM_HEIGHT as i16 {
            for dx in 0..WORM_WIDTH as i16 {
                let px = x + dx;
                let py = y + dy;
                if px < 0 || py < 0 {
                    return false;
                }
                if px >= terrain.width as i16 || py >= terrain.height as i16 {
                    return false;
                }
                if terrain.is_solid(px as usize, py as usize) {
                    return false;
                }
            }
        }
        true
    }

    /// Handle landing after a fall.
    fn land(&mut self) {
        self.vy = 0;
        self.vx = 0;
        self.state = WormState::Idle;

        // Calculate fall damage
        if self.fall_distance > FALL_DAMAGE_THRESHOLD {
            let damage_pixels = self.fall_distance - FALL_DAMAGE_THRESHOLD;
            let damage = ((damage_pixels as u32 * FALL_DAMAGE_PER_PIXEL as u32) / 1).min(255) as u8;
            self.damage(damage);
        }

        self.fall_distance = 0;
    }

    /// Get team color palette index.
    pub fn team_color(&self) -> u8 {
        // Team colors at palette indices 176-191 (4 shades each)
        176 + self.team * 4
    }

    /// Apply knockback from an explosion.
    pub fn knockback(&mut self, source_x: i16, source_y: i16, power: i16) {
        if !self.state.can_be_damaged() {
            return;
        }

        let (cx, cy) = self.center();
        let dx = cx - source_x;
        let dy = cy - source_y;
        let dist = ((dx * dx + dy * dy) as f32).sqrt().max(1.0);

        self.vx = (dx as f32 * power as f32 / dist) as i16;
        self.vy = (dy as f32 * power as f32 / dist) as i16;
        self.state = WormState::Damaged;
    }
}

/// Collection of worms organized by team.
#[derive(Clone, Debug, Default)]
pub struct WormTeams {
    /// All worms in the game.
    pub worms: Vec<Worm>,
    /// Number of teams.
    pub num_teams: u8,
    /// Worms per team.
    pub worms_per_team: u8,
}

impl WormTeams {
    /// Create teams with specified number of worms each.
    pub fn new(num_teams: u8, worms_per_team: u8) -> Self {
        Self {
            worms: Vec::new(),
            num_teams,
            worms_per_team,
        }
    }

    /// Add a worm to a team.
    pub fn add_worm(&mut self, x: i16, y: i16, team: u8) {
        let id = self.worms.iter().filter(|w| w.team == team).count() as u8;
        self.worms.push(Worm::new(x, y, team, id));
    }

    /// Get all worms on a team.
    pub fn team_worms(&self, team: u8) -> impl Iterator<Item = &Worm> {
        self.worms.iter().filter(move |w| w.team == team)
    }

    /// Get mutable reference to all worms on a team.
    pub fn team_worms_mut(&mut self, team: u8) -> impl Iterator<Item = &mut Worm> {
        self.worms.iter_mut().filter(move |w| w.team == team)
    }

    /// Count alive worms on a team.
    pub fn alive_count(&self, team: u8) -> usize {
        self.team_worms(team).filter(|w| w.is_alive()).count()
    }

    /// Check if a team is eliminated.
    pub fn team_eliminated(&self, team: u8) -> bool {
        self.alive_count(team) == 0
    }

    /// Get the winning team (if only one remains).
    pub fn winning_team(&self) -> Option<u8> {
        let alive_teams: Vec<u8> = (0..self.num_teams)
            .filter(|&t| self.alive_count(t) > 0)
            .collect();

        if alive_teams.len() == 1 {
            Some(alive_teams[0])
        } else {
            None
        }
    }

    /// Update all worms.
    pub fn update_all(&mut self, terrain: &Terrain) {
        for worm in &mut self.worms {
            worm.update(terrain);
        }
    }

    /// Find worm at position (for targeting).
    pub fn worm_at(&self, x: i16, y: i16) -> Option<usize> {
        for (idx, worm) in self.worms.iter().enumerate() {
            if !worm.is_alive() {
                continue;
            }
            let (wx, wy, ww, wh) = worm.bounds();
            if x >= wx && x < wx + ww as i16 && y >= wy && y < wy + wh as i16 {
                return Some(idx);
            }
        }
        None
    }

    /// Apply explosion damage to all worms in range.
    pub fn apply_explosion(&mut self, cx: i16, cy: i16, radius: i16, damage: u8, knockback: i16) {
        let r2 = (radius * radius) as i32;

        for worm in &mut self.worms {
            if !worm.is_alive() {
                continue;
            }

            let (wx, wy) = worm.center();
            let dx = (wx - cx) as i32;
            let dy = (wy - cy) as i32;
            let d2 = dx * dx + dy * dy;

            if d2 < r2 {
                // Distance-based damage falloff
                let distance = (d2 as f32).sqrt();
                let falloff = 1.0 - (distance / radius as f32);
                let actual_damage = (damage as f32 * falloff) as u8;

                worm.damage(actual_damage);
                worm.knockback(cx, cy, (knockback as f32 * falloff) as i16);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================================================
    // Direction tests
    // ========================================================================

    #[test]
    fn test_direction_dx() {
        assert_eq!(Direction::Right.dx(), 1);
        assert_eq!(Direction::Left.dx(), -1);
    }

    #[test]
    fn test_direction_flip() {
        assert_eq!(Direction::Right.flip(), Direction::Left);
        assert_eq!(Direction::Left.flip(), Direction::Right);
    }

    // ========================================================================
    // WormState tests
    // ========================================================================

    #[test]
    fn test_state_can_act() {
        assert!(WormState::Idle.can_act());
        assert!(WormState::Walking.can_act());
        assert!(!WormState::Falling.can_act());
        assert!(!WormState::Dead.can_act());
    }

    #[test]
    fn test_state_can_be_damaged() {
        assert!(WormState::Idle.can_be_damaged());
        assert!(WormState::Falling.can_be_damaged());
        assert!(!WormState::Dead.can_be_damaged());
        assert!(!WormState::Drowning.can_be_damaged());
    }

    // ========================================================================
    // Worm basic tests
    // ========================================================================

    #[test]
    fn test_worm_new() {
        let worm = Worm::new(100, 50, 1, 2);
        assert_eq!(worm.x, 100);
        assert_eq!(worm.y, 50);
        assert_eq!(worm.team, 1);
        assert_eq!(worm.id, 2);
        assert_eq!(worm.health, 100);
        assert!(worm.is_alive());
    }

    #[test]
    fn test_worm_bounds() {
        let worm = Worm::new(100, 50, 0, 0);
        let (x, y, w, h) = worm.bounds();
        assert_eq!(x, 100);
        assert_eq!(y, 50);
        assert_eq!(w, WORM_WIDTH);
        assert_eq!(h, WORM_HEIGHT);
    }

    #[test]
    fn test_worm_center() {
        let worm = Worm::new(100, 50, 0, 0);
        let (cx, cy) = worm.center();
        assert_eq!(cx, 100 + WORM_WIDTH as i16 / 2);
        assert_eq!(cy, 50 + WORM_HEIGHT as i16 / 2);
    }

    // ========================================================================
    // Health tests
    // ========================================================================

    #[test]
    fn test_damage() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.damage(30);
        assert_eq!(worm.health, 70);
        assert_eq!(worm.state, WormState::Damaged);
    }

    #[test]
    fn test_damage_kills() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.damage(100);
        assert_eq!(worm.health, 0);
        assert_eq!(worm.state, WormState::Dead);
        assert!(!worm.is_alive());
    }

    #[test]
    fn test_damage_dead_worm() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.state = WormState::Dead;
        worm.health = 0;
        worm.damage(50); // Should have no effect
        assert_eq!(worm.health, 0);
    }

    #[test]
    fn test_heal() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.health = 50;
        worm.heal(30);
        assert_eq!(worm.health, 80);
    }

    #[test]
    fn test_heal_max() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.health = 90;
        worm.heal(50);
        assert_eq!(worm.health, 100); // Capped at 100
    }

    // ========================================================================
    // Movement tests
    // ========================================================================

    #[test]
    fn test_walk_changes_direction() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.walk(Direction::Left);
        assert_eq!(worm.facing, Direction::Left);
        assert_eq!(worm.state, WormState::Walking);
    }

    #[test]
    fn test_stop() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.state = WormState::Walking;
        worm.stop();
        assert_eq!(worm.state, WormState::Idle);
    }

    #[test]
    fn test_jump() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.facing = Direction::Right;
        worm.jump(10);
        assert_eq!(worm.vy, -10);
        assert_eq!(worm.vx, 5); // half of power in facing direction
        assert_eq!(worm.state, WormState::Jumping);
    }

    #[test]
    fn test_cant_act_while_falling() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.state = WormState::Falling;
        worm.walk(Direction::Left);
        assert_eq!(worm.facing, Direction::Right); // Unchanged
    }

    // ========================================================================
    // Aim tests
    // ========================================================================

    #[test]
    fn test_adjust_aim() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.aim_angle = 64; // Pointing up
        worm.adjust_aim(10);
        assert_eq!(worm.aim_angle, 74);
    }

    #[test]
    fn test_adjust_aim_wraps() {
        let mut worm = Worm::new(0, 0, 0, 0);
        worm.aim_angle = 250;
        worm.adjust_aim(10);
        assert_eq!(worm.aim_angle, 4); // Wrapped
    }

    // ========================================================================
    // Physics tests (require terrain)
    // ========================================================================

    #[test]
    fn test_on_ground() {
        let mut terrain = Terrain::new(100, 100);
        // Create ground at y=60
        for x in 0..100 {
            terrain.set(x, 60, Material::Dirt);
        }

        let worm = Worm::new(50, 50, 0, 0); // Feet at y=60
        assert!(worm.on_ground(&terrain));
    }

    #[test]
    fn test_not_on_ground() {
        let terrain = Terrain::new(100, 100); // Empty
        let worm = Worm::new(50, 50, 0, 0);
        assert!(!worm.on_ground(&terrain));
    }

    #[test]
    fn test_falling_starts() {
        let terrain = Terrain::new(100, 100); // Empty (no ground)
        let mut worm = Worm::new(50, 50, 0, 0);
        worm.state = WormState::Idle;

        worm.update(&terrain);

        assert_eq!(worm.state, WormState::Falling);
    }

    #[test]
    fn test_falling_lands() {
        let mut terrain = Terrain::new(100, 100);
        // Create ground at y=80
        for x in 0..100 {
            terrain.set(x, 80, Material::Dirt);
        }

        let mut worm = Worm::new(50, 60, 0, 0); // Will fall
        worm.state = WormState::Falling;
        worm.vy = 5;

        // Run updates until landed
        for _ in 0..20 {
            worm.update(&terrain);
            if worm.state == WormState::Idle {
                break;
            }
        }

        assert_eq!(worm.state, WormState::Idle);
        assert_eq!(worm.vy, 0);
    }

    #[test]
    fn test_fall_damage() {
        let mut terrain = Terrain::new(100, 200);
        // Ground at bottom
        for x in 0..100 {
            terrain.set(x, 199, Material::Dirt);
        }

        let mut worm = Worm::new(50, 50, 0, 0);
        worm.state = WormState::Falling;
        worm.fall_distance = 50; // Above threshold

        // Simulate landing
        worm.y = 189; // Just above ground
        worm.update(&terrain);

        // Should take fall damage
        assert!(worm.health < 100);
    }

    // ========================================================================
    // Knockback tests
    // ========================================================================

    #[test]
    fn test_knockback() {
        let mut worm = Worm::new(100, 50, 0, 0);
        worm.knockback(50, 50, 10); // Explosion to the left

        assert!(worm.vx > 0); // Pushed right
        assert_eq!(worm.state, WormState::Damaged);
    }

    // ========================================================================
    // Team tests
    // ========================================================================

    #[test]
    fn test_teams_new() {
        let teams = WormTeams::new(2, 3);
        assert_eq!(teams.num_teams, 2);
        assert_eq!(teams.worms_per_team, 3);
    }

    #[test]
    fn test_teams_add_worm() {
        let mut teams = WormTeams::new(2, 3);
        teams.add_worm(100, 50, 0);
        teams.add_worm(200, 50, 0);
        teams.add_worm(300, 50, 1);

        assert_eq!(teams.worms.len(), 3);
        assert_eq!(teams.alive_count(0), 2);
        assert_eq!(teams.alive_count(1), 1);
    }

    #[test]
    fn test_teams_elimination() {
        let mut teams = WormTeams::new(2, 1);
        teams.add_worm(100, 50, 0);
        teams.add_worm(200, 50, 1);

        assert!(!teams.team_eliminated(0));

        teams.worms[0].health = 0;
        teams.worms[0].state = WormState::Dead;

        assert!(teams.team_eliminated(0));
    }

    #[test]
    fn test_teams_winning() {
        let mut teams = WormTeams::new(2, 1);
        teams.add_worm(100, 50, 0);
        teams.add_worm(200, 50, 1);

        assert_eq!(teams.winning_team(), None);

        teams.worms[1].health = 0;
        teams.worms[1].state = WormState::Dead;

        assert_eq!(teams.winning_team(), Some(0));
    }

    #[test]
    fn test_teams_explosion() {
        let mut teams = WormTeams::new(2, 1);
        teams.add_worm(100, 50, 0);
        teams.add_worm(110, 50, 1); // Close by

        teams.apply_explosion(105, 55, 30, 50, 10);

        // Both should be damaged
        assert!(teams.worms[0].health < 100);
        assert!(teams.worms[1].health < 100);
    }

    #[test]
    fn test_worm_at() {
        let mut teams = WormTeams::new(2, 1);
        teams.add_worm(100, 50, 0);

        assert_eq!(teams.worm_at(104, 55), Some(0));
        assert_eq!(teams.worm_at(0, 0), None);
    }
}
