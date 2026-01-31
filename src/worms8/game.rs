//! WORMS-8 Game State Machine - Turn-based gameplay management.
//!
//! This module implements the core game loop for Worms-style artillery combat,
//! managing turn progression, input handling, and win conditions.
//!
//! # Game Phases
//!
//! The game progresses through distinct phases:
//!
//! ```text
//! Setup → Aiming → Firing → Resolving → NextTurn → (repeat or GameOver)
//! ```
//!
//! - **Setup**: Initial state, waiting for player to start
//! - **Aiming**: Active player can move, aim, and fire
//! - **Firing**: Projectile is in flight, no player input
//! - **Resolving**: Explosions settle, worms fall, damage applied
//! - **NextTurn**: Transition to next team
//! - **GameOver**: A team has won (only one team remaining)
//!
//! # Turn Structure
//!
//! Each turn has a 45-second timer during the Aiming phase. Players can:
//! - Move their worm (arrow keys)
//! - Aim up/down
//! - Jump
//! - Select weapons
//! - Fire (hold to charge power)
//!
//! After firing, there's a 5-second retreat time, then projectile resolution.
//!
//! # Wind System
//!
//! Wind changes randomly each turn, affecting projectile trajectories.
//! Wind strength ranges from -5 to +5, displayed as a horizontal indicator.
//!
//! # Example
//!
//! ```
//! use chip8_stwo_vm::worms8::game::{Game, GamePhase, GameInput};
//!
//! // Create a 2v2 game
//! let mut game = Game::new(2, 2, 12345);
//! assert_eq!(game.phase, GamePhase::Setup);
//!
//! // Start the game
//! game.handle_input(GameInput::Start);
//! assert_eq!(game.phase, GamePhase::Aiming);
//!
//! // Move and aim
//! game.handle_input(GameInput::Right);
//! game.handle_input(GameInput::AimUp);
//!
//! // Fire with charged power
//! game.handle_input(GameInput::Fire);
//! for _ in 0..30 { game.update(); } // Charge power
//! game.release_fire();
//!
//! assert_eq!(game.phase, GamePhase::Firing);
//! ```
//!
//! # Camera System
//!
//! The camera automatically follows the action:
//! - During Aiming: follows the active worm
//! - During Firing: follows the projectile
//! - Smooth interpolation for pleasant viewing
//!
//! # Determinism
//!
//! The game is fully deterministic given the same seed. This enables:
//! - Replay recording/playback
//! - Zero-knowledge proof generation
//! - Networked multiplayer with input synchronization

use super::terrain::{Terrain, TerrainConfig};
use super::worm::{Worm, WormTeams};
use super::weapons::{ProjectileManager, WeaponType};

/// Turn timer duration in frames (at 60fps).
pub const TURN_TIME: u16 = 45 * 60; // 45 seconds
/// Time allowed for retreat after firing.
pub const RETREAT_TIME: u16 = 5 * 60; // 5 seconds
/// Time to watch projectiles resolve.
pub const RESOLVE_TIME: u16 = 10 * 60; // 10 seconds

/// Ammunition tracking per team.
#[derive(Clone, Debug)]
pub struct TeamAmmo {
    /// Ammo count per weapon type. None = unlimited.
    ammo: [Option<u8>; 10],
}

impl Default for TeamAmmo {
    fn default() -> Self {
        Self::new()
    }
}

impl TeamAmmo {
    /// Create new ammo with Worms-style defaults.
    pub fn new() -> Self {
        Self {
            ammo: [
                None,       // Bazooka - unlimited
                Some(5),    // Grenade - 5
                Some(2),    // Dynamite - 2
                Some(2),    // ClusterBomb - 2
                Some(3),    // Shotgun - 3
                Some(2),    // Uzi - 2
                Some(1),    // AirStrike - 1
                Some(3),    // Blowtorch - 3
                Some(2),    // Drill - 2
                Some(2),    // Teleport - 2
            ],
        }
    }

    /// Get ammo count for weapon. None = unlimited.
    pub fn get(&self, weapon: WeaponType) -> Option<u8> {
        self.ammo[weapon as usize]
    }

    /// Check if weapon can be fired (has ammo).
    pub fn can_fire(&self, weapon: WeaponType) -> bool {
        match self.ammo[weapon as usize] {
            None => true,
            Some(count) => count > 0,
        }
    }

    /// Use one ammo for the weapon. Returns false if no ammo.
    pub fn use_ammo(&mut self, weapon: WeaponType) -> bool {
        match &mut self.ammo[weapon as usize] {
            None => true,
            Some(count) if *count > 0 => {
                *count -= 1;
                true
            }
            _ => false,
        }
    }

    /// Add ammo for a weapon (e.g., from crate pickup).
    pub fn add_ammo(&mut self, weapon: WeaponType, amount: u8) {
        if let Some(count) = &mut self.ammo[weapon as usize] {
            *count = count.saturating_add(amount);
        }
    }
}

/// Game state phases.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum GamePhase {
    /// Initial setup / menu.
    #[default]
    Setup,
    /// Player is aiming and can move.
    Aiming,
    /// Projectile is in flight.
    Firing,
    /// Watching explosions and worms falling.
    Resolving,
    /// Transitioning to next turn.
    NextTurn,
    /// Game over - someone won.
    GameOver,
}

/// Input commands the player can issue.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameInput {
    /// Move left.
    Left,
    /// Move right.
    Right,
    /// Aim up.
    AimUp,
    /// Aim down.
    AimDown,
    /// Jump.
    Jump,
    /// Fire weapon.
    Fire,
    /// Select next weapon.
    NextWeapon,
    /// Select previous weapon.
    PrevWeapon,
    /// Start game (from setup).
    Start,
}

/// Camera state for following action.
#[derive(Clone, Debug, Default)]
pub struct Camera {
    /// Camera center X.
    pub x: i16,
    /// Camera center Y.
    pub y: i16,
    /// Target X (smoothly interpolate to).
    pub target_x: i16,
    /// Target Y.
    pub target_y: i16,
    /// Camera smoothing factor (0-256, higher = snappier).
    pub smoothing: u8,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            x: 160,
            y: 100,
            target_x: 160,
            target_y: 100,
            smoothing: 32,
        }
    }

    /// Set camera target.
    pub fn follow(&mut self, x: i16, y: i16) {
        self.target_x = x.clamp(0, 320);
        self.target_y = y.clamp(0, 200);
    }

    /// Update camera position (smooth interpolation).
    pub fn update(&mut self) {
        let dx = self.target_x - self.x;
        let dy = self.target_y - self.y;

        self.x += dx * self.smoothing as i16 / 256;
        self.y += dy * self.smoothing as i16 / 256;

        // Snap if very close
        if dx.abs() < 2 {
            self.x = self.target_x;
        }
        if dy.abs() < 2 {
            self.y = self.target_y;
        }
    }
}

/// Main game state.
#[derive(Clone)]
pub struct Game {
    /// Current game phase.
    pub phase: GamePhase,
    /// Terrain data.
    pub terrain: Terrain,
    /// All worms.
    pub worms: WormTeams,
    /// Projectile manager.
    pub projectiles: ProjectileManager,
    /// Camera.
    pub camera: Camera,
    /// Current team's turn (0-3).
    pub current_team: u8,
    /// Current worm index within team.
    pub current_worm_idx: usize,
    /// Turn timer (frames remaining).
    pub turn_timer: u16,
    /// Currently selected weapon.
    pub selected_weapon: WeaponType,
    /// Fire power (0-100).
    pub fire_power: u8,
    /// Is power charging?
    pub charging: bool,
    /// Winning team (if game over).
    pub winner: Option<u8>,
    /// Random seed.
    pub seed: u32,
    /// Turn counter.
    pub turn_number: u32,
    /// Ammunition per team (indexed by team number).
    pub team_ammo: Vec<TeamAmmo>,
}

impl Game {
    /// Create a new game with the given configuration.
    pub fn new(num_teams: u8, worms_per_team: u8, seed: u32) -> Self {
        let config = TerrainConfig {
            seed,
            ..Default::default()
        };
        let terrain = Terrain::generate(&config);
        let mut worms = WormTeams::new(num_teams, worms_per_team);

        // Place worms on terrain (avoid water at bottom)
        let mut rng_state = seed;
        let water_line = (terrain.height as i16) - 30; // Approximate water zone

        for team in 0..num_teams {
            for _ in 0..worms_per_team {
                // Try multiple spawn positions to avoid water
                for _attempt in 0..10 {
                    let x = Self::next_rng(&mut rng_state, 40, 280) as i16;
                    if let Some(surface_y) = terrain.surface_y(x as usize) {
                        let y = surface_y as i16 - 10; // Above surface

                        // Ensure spawn is above water line
                        if y < water_line {
                            worms.add_worm(x, y, team);
                            break;
                        }
                    }
                }
            }
        }

        let mut projectiles = ProjectileManager::new();
        projectiles.randomize_wind(&mut || Self::next_rng(&mut rng_state, 0, u32::MAX));

        // Initialize ammo for each team
        let team_ammo = (0..num_teams).map(|_| TeamAmmo::new()).collect();

        Self {
            phase: GamePhase::Setup,
            terrain,
            worms,
            projectiles,
            camera: Camera::new(),
            current_team: 0,
            current_worm_idx: 0,
            turn_timer: TURN_TIME,
            selected_weapon: WeaponType::Bazooka,
            fire_power: 0,
            charging: false,
            winner: None,
            seed,
            turn_number: 0,
            team_ammo,
        }
    }

    /// Simple RNG helper.
    fn next_rng(state: &mut u32, min: u32, max: u32) -> u32 {
        *state ^= *state << 13;
        *state ^= *state >> 17;
        *state ^= *state << 5;
        if max > min {
            min + (*state % (max - min))
        } else {
            min
        }
    }

    /// Get the currently active worm (if any).
    pub fn active_worm(&self) -> Option<&Worm> {
        self.worms.team_worms(self.current_team)
            .filter(|w| w.is_alive())
            .nth(self.current_worm_idx)
    }

    /// Get mutable reference to active worm.
    pub fn active_worm_mut(&mut self) -> Option<&mut Worm> {
        let team = self.current_team;
        let idx = self.current_worm_idx;
        self.worms.worms.iter_mut()
            .filter(|w| w.team == team && w.is_alive())
            .nth(idx)
    }

    /// Get ammo count for current team's selected weapon.
    /// Returns None for unlimited ammo, Some(count) otherwise.
    pub fn current_weapon_ammo(&self) -> Option<u8> {
        let team_idx = self.current_team as usize;
        if team_idx < self.team_ammo.len() {
            self.team_ammo[team_idx].get(self.selected_weapon)
        } else {
            None
        }
    }

    /// Check if current team can fire the selected weapon.
    pub fn can_fire_weapon(&self) -> bool {
        let team_idx = self.current_team as usize;
        if team_idx < self.team_ammo.len() {
            self.team_ammo[team_idx].can_fire(self.selected_weapon)
        } else {
            true
        }
    }

    /// Start the game.
    pub fn start(&mut self) {
        self.phase = GamePhase::Aiming;
        self.turn_timer = TURN_TIME;
        self.select_next_worm();
    }

    /// Select the next worm for the current team.
    fn select_next_worm(&mut self) {
        let alive_count = self.worms.alive_count(self.current_team);
        if alive_count == 0 {
            self.advance_team();
            return;
        }

        self.current_worm_idx = (self.current_worm_idx + 1) % alive_count;

        // Focus camera on active worm
        if let Some(worm) = self.active_worm() {
            let (cx, cy) = worm.center();
            self.camera.follow(cx, cy);
        }
    }

    /// Advance to the next team.
    fn advance_team(&mut self) {
        let starting_team = self.current_team;

        loop {
            self.current_team = (self.current_team + 1) % self.worms.num_teams;

            // Check for winner
            if let Some(winner) = self.worms.winning_team() {
                self.winner = Some(winner);
                self.phase = GamePhase::GameOver;
                return;
            }

            // Found a team with alive worms
            if self.worms.alive_count(self.current_team) > 0 {
                break;
            }

            // Prevent infinite loop
            if self.current_team == starting_team {
                self.phase = GamePhase::GameOver;
                return;
            }
        }

        self.current_worm_idx = 0;
        self.turn_number += 1;

        // Randomize wind for new turn
        let mut rng_state = self.seed.wrapping_add(self.turn_number);
        self.projectiles.randomize_wind(&mut || Self::next_rng(&mut rng_state, 0, u32::MAX));
    }

    /// Handle player input.
    pub fn handle_input(&mut self, input: GameInput) {
        match self.phase {
            GamePhase::Setup => {
                if input == GameInput::Start {
                    self.start();
                }
            }

            GamePhase::Aiming => {
                if let Some(worm) = self.active_worm_mut() {
                    match input {
                        GameInput::Left => worm.walk(super::worm::Direction::Left),
                        GameInput::Right => worm.walk(super::worm::Direction::Right),
                        GameInput::AimUp => worm.adjust_aim(-4),
                        GameInput::AimDown => worm.adjust_aim(4),
                        GameInput::Jump => worm.jump(8),
                        GameInput::Fire => {
                            self.charging = true;
                            self.fire_power = 0;
                        }
                        GameInput::NextWeapon => self.cycle_weapon(1),
                        GameInput::PrevWeapon => self.cycle_weapon(-1),
                        _ => {}
                    }
                }
            }

            GamePhase::Firing | GamePhase::Resolving | GamePhase::NextTurn => {
                // No input during these phases
            }

            GamePhase::GameOver => {
                if input == GameInput::Start {
                    // Could restart game here
                }
            }
        }
    }

    /// Release fire button.
    pub fn release_fire(&mut self) {
        if self.charging && self.phase == GamePhase::Aiming {
            self.charging = false;
            // Require minimum power to fire (prevents accidental zero-power shots)
            if self.fire_power >= 5 {
                self.fire_weapon();
            }
        }
    }

    /// Fire the selected weapon.
    fn fire_weapon(&mut self) {
        // Check ammo first
        let team_idx = self.current_team as usize;
        if team_idx < self.team_ammo.len() {
            if !self.team_ammo[team_idx].can_fire(self.selected_weapon) {
                // No ammo - can't fire
                return;
            }
            // Consume ammo
            self.team_ammo[team_idx].use_ammo(self.selected_weapon);
        }

        // Get worm info before borrowing self mutably
        let worm_info = self.active_worm().map(|w| {
            (w.x, w.y, w.muzzle_position(), w.aim_angle, w.team, w.facing)
        });

        if let Some((worm_x, worm_y, (mx, my), angle, team, facing)) = worm_info {
            match self.selected_weapon {
                // Hitscan weapons - instant hit
                WeaponType::Shotgun | WeaponType::Uzi => {
                    self.projectiles.fire_hitscan(
                        mx, my, angle,
                        self.selected_weapon,
                        &mut self.terrain,
                        &mut self.worms,
                    );
                    self.phase = GamePhase::Resolving;
                }

                // Teleport - instant move, no projectile
                WeaponType::Teleport => {
                    let angle_rad = (angle as f32) * std::f32::consts::PI * 2.0 / 256.0;
                    let distance = (self.fire_power as f32) * 2.0; // Power determines distance
                    let mut target_x = worm_x + (angle_rad.cos() * distance) as i16 * facing.dx();
                    let mut target_y = worm_y - (angle_rad.sin() * distance) as i16;

                    // Clamp to terrain bounds
                    target_x = target_x.clamp(10, self.terrain.width as i16 - 10);
                    target_y = target_y.clamp(10, self.terrain.height as i16 - 10);

                    // Find a safe landing spot (not inside solid terrain)
                    // Search upward from target position to find air
                    let mut safe_y = target_y;
                    for dy in 0..50 {
                        let check_y = target_y - dy;
                        if check_y < 0 {
                            break;
                        }
                        if !self.terrain.is_solid(target_x as usize, check_y as usize) {
                            safe_y = check_y;
                            break;
                        }
                    }
                    target_y = safe_y;

                    // Find the active worm and move it
                    if let Some(worm) = self.worms.worms.iter_mut()
                        .find(|w| w.team == team && w.is_alive())
                    {
                        worm.x = target_x;
                        worm.y = target_y;
                    }
                    self.phase = GamePhase::Resolving;
                }

                // Blowtorch - dig horizontally (power controls length)
                WeaponType::Blowtorch => {
                    let dig_length = 20 + (self.fire_power as i16 / 2); // 20-70 pixels based on power
                    let dig_height = 10; // Tunnel height
                    let dir = facing.dx();

                    for dx in 0..dig_length {
                        let px = (worm_x + dx * dir) as i32;
                        for dy in -dig_height/2..dig_height/2 {
                            let py = (worm_y + dy) as i32;
                            if px >= 0 && px < self.terrain.width as i32 &&
                               py >= 0 && py < self.terrain.height as i32 {
                                self.terrain.set(px as usize, py as usize, super::terrain::Material::Air);
                            }
                        }
                    }
                    self.phase = GamePhase::Resolving;
                }

                // Drill - dig downward (power controls depth)
                WeaponType::Drill => {
                    let dig_depth = 15 + (self.fire_power as i16 / 2); // 15-65 pixels based on power
                    let dig_width = 8;

                    for dy in 0..dig_depth {
                        let py = (worm_y + dy) as i32;
                        for dx in -dig_width/2..dig_width/2 {
                            let px = (worm_x + dx) as i32;
                            if px >= 0 && px < self.terrain.width as i32 &&
                               py >= 0 && py < self.terrain.height as i32 {
                                self.terrain.set(px as usize, py as usize, super::terrain::Material::Air);
                            }
                        }
                    }
                    self.phase = GamePhase::Resolving;
                }

                // AirStrike - projectiles from above
                WeaponType::AirStrike => {
                    let angle_rad = (angle as f32) * std::f32::consts::PI * 2.0 / 256.0;
                    let target_x = mx + (angle_rad.cos() * (self.fire_power as f32) * 2.0) as i16 * facing.dx();

                    // Spawn 5 missiles from top of screen, clamped to bounds
                    for i in 0..5 {
                        let spawn_x = (target_x + (i as i16 - 2) * 15)
                            .clamp(5, self.terrain.width as i16 - 5);
                        let spawn_y = 10i16; // Top of screen
                        self.projectiles.projectiles.push(
                            super::weapons::Projectile::new(
                                spawn_x, spawn_y,
                                0, 20, // Straight down
                                WeaponType::AirStrike,
                                team,
                            )
                        );
                    }
                    self.phase = GamePhase::Firing;
                }

                // Regular ballistic weapons (including Dynamite - throwable like grenade)
                _ => {
                    self.projectiles.fire(
                        mx, my, angle,
                        self.fire_power,
                        self.selected_weapon,
                        team,
                    );
                    self.phase = GamePhase::Firing;
                }
            }
        }
        self.fire_power = 0;
    }

    /// Cycle through weapons.
    fn cycle_weapon(&mut self, delta: i8) {
        const WEAPONS: [WeaponType; 10] = [
            WeaponType::Bazooka,
            WeaponType::Grenade,
            WeaponType::Dynamite,
            WeaponType::ClusterBomb,
            WeaponType::Shotgun,
            WeaponType::Uzi,
            WeaponType::AirStrike,
            WeaponType::Blowtorch,
            WeaponType::Drill,
            WeaponType::Teleport,
        ];

        let current_idx = WEAPONS.iter()
            .position(|&w| w == self.selected_weapon)
            .unwrap_or(0);

        let new_idx = if delta > 0 {
            (current_idx + 1) % WEAPONS.len()
        } else {
            (current_idx + WEAPONS.len() - 1) % WEAPONS.len()
        };

        self.selected_weapon = WEAPONS[new_idx];
    }

    /// Update game state for one frame.
    pub fn update(&mut self) {
        // Update camera
        self.camera.update();

        match self.phase {
            GamePhase::Setup => {
                // Waiting for start
            }

            GamePhase::Aiming => {
                // Find active worm index
                let active_idx = self.worms.worms.iter()
                    .position(|w| w.team == self.current_team && w.is_alive());

                if let Some(idx) = active_idx {
                    // Update worm with terrain reference
                    self.worms.worms[idx].update(&self.terrain);

                    // Stop walking if no input
                    if self.worms.worms[idx].state == super::worm::WormState::Walking {
                        self.worms.worms[idx].stop();
                    }

                    // Update camera to follow worm
                    let (cx, cy) = self.worms.worms[idx].center();
                    self.camera.follow(cx, cy);
                }

                // Charge power while fire held
                if self.charging {
                    self.fire_power = (self.fire_power + 1).min(100);
                }

                // Turn timer
                if self.turn_timer > 0 {
                    self.turn_timer -= 1;
                } else {
                    // Time's up - reset charging state
                    self.charging = false;
                    self.fire_power = 0;
                    self.phase = GamePhase::NextTurn;
                }
            }

            GamePhase::Firing => {
                // Update projectiles
                self.projectiles.update(&mut self.terrain, &mut self.worms);

                // Follow first active projectile
                if let Some(proj) = self.projectiles.projectiles.first() {
                    let (px, py) = proj.pixel_pos();
                    self.camera.follow(px, py);
                }

                // Transition to resolving when no projectiles
                if !self.projectiles.has_active() {
                    self.phase = GamePhase::Resolving;
                    self.turn_timer = RESOLVE_TIME;
                }
            }

            GamePhase::Resolving => {
                // Update all worms (physics, falling, etc.)
                self.worms.update_all(&self.terrain);

                // Check if all worms stable
                let all_stable = self.worms.worms.iter()
                    .filter(|w| w.is_alive())
                    .all(|w| w.state == super::worm::WormState::Idle);

                if all_stable || self.turn_timer == 0 {
                    self.phase = GamePhase::NextTurn;
                }

                if self.turn_timer > 0 {
                    self.turn_timer -= 1;
                }
            }

            GamePhase::NextTurn => {
                // Reset charging state for new turn
                self.charging = false;
                self.fire_power = 0;

                self.advance_team();
                if self.phase != GamePhase::GameOver {
                    self.phase = GamePhase::Aiming;
                    self.turn_timer = TURN_TIME;
                    self.select_next_worm();
                }
            }

            GamePhase::GameOver => {
                // Game ended
            }
        }
    }

    /// Check if game is over.
    pub fn is_game_over(&self) -> bool {
        self.phase == GamePhase::GameOver
    }

    /// Get the current wind strength.
    pub fn wind(&self) -> i16 {
        self.projectiles.wind
    }

    /// Get the turn timer as seconds.
    pub fn turn_seconds(&self) -> u8 {
        (self.turn_timer / 60) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================================================
    // Camera tests
    // ========================================================================

    #[test]
    fn test_camera_new() {
        let camera = Camera::new();
        assert_eq!(camera.x, 160);
        assert_eq!(camera.y, 100);
    }

    #[test]
    fn test_camera_follow() {
        let mut camera = Camera::new();
        camera.follow(200, 150);
        assert_eq!(camera.target_x, 200);
        assert_eq!(camera.target_y, 150);
    }

    #[test]
    fn test_camera_update() {
        let mut camera = Camera::new();
        camera.x = 100;
        camera.target_x = 200;
        camera.smoothing = 128; // 50%

        camera.update();

        // Should move towards target
        assert!(camera.x > 100);
        assert!(camera.x < 200);
    }

    #[test]
    fn test_camera_snap() {
        let mut camera = Camera::new();
        camera.x = 199;
        camera.target_x = 200;

        camera.update();

        // Should snap when close
        assert_eq!(camera.x, 200);
    }

    // ========================================================================
    // Game creation tests
    // ========================================================================

    #[test]
    fn test_game_new() {
        let game = Game::new(2, 2, 12345);
        assert_eq!(game.phase, GamePhase::Setup);
        assert_eq!(game.worms.num_teams, 2);
        assert_eq!(game.worms.worms_per_team, 2);
        assert_eq!(game.worms.worms.len(), 4);
    }

    #[test]
    fn test_game_start() {
        let mut game = Game::new(2, 2, 12345);
        game.start();
        assert_eq!(game.phase, GamePhase::Aiming);
        assert_eq!(game.turn_timer, TURN_TIME);
    }

    #[test]
    fn test_game_determinism() {
        let game1 = Game::new(2, 2, 12345);
        let game2 = Game::new(2, 2, 12345);

        // Same seed should produce same initial state
        assert_eq!(game1.worms.worms.len(), game2.worms.worms.len());
        for i in 0..game1.worms.worms.len() {
            assert_eq!(game1.worms.worms[i].x, game2.worms.worms[i].x);
            assert_eq!(game1.worms.worms[i].y, game2.worms.worms[i].y);
        }
    }

    // ========================================================================
    // Turn management tests
    // ========================================================================

    #[test]
    fn test_advance_team() {
        let mut game = Game::new(2, 1, 12345);
        game.start();
        assert_eq!(game.current_team, 0);

        game.advance_team();
        assert_eq!(game.current_team, 1);

        game.advance_team();
        assert_eq!(game.current_team, 0); // Wraps around
    }

    #[test]
    fn test_skip_eliminated_team() {
        let mut game = Game::new(3, 1, 12345);
        game.start();

        // Eliminate team 1
        for worm in &mut game.worms.worms {
            if worm.team == 1 {
                worm.health = 0;
                worm.state = super::super::worm::WormState::Dead;
            }
        }

        game.current_team = 0;
        game.advance_team();

        // Should skip team 1
        assert_eq!(game.current_team, 2);
    }

    #[test]
    fn test_game_over_detection() {
        let mut game = Game::new(2, 1, 12345);
        game.start();

        // Eliminate team 1
        for worm in &mut game.worms.worms {
            if worm.team == 1 {
                worm.health = 0;
                worm.state = super::super::worm::WormState::Dead;
            }
        }

        game.advance_team();

        assert_eq!(game.phase, GamePhase::GameOver);
        assert_eq!(game.winner, Some(0));
    }

    // ========================================================================
    // Input handling tests
    // ========================================================================

    #[test]
    fn test_input_in_setup() {
        let mut game = Game::new(2, 1, 12345);
        game.handle_input(GameInput::Start);
        assert_eq!(game.phase, GamePhase::Aiming);
    }

    #[test]
    fn test_weapon_cycling() {
        let mut game = Game::new(2, 1, 12345);
        game.start();
        assert_eq!(game.selected_weapon, WeaponType::Bazooka);

        game.cycle_weapon(1);
        assert_eq!(game.selected_weapon, WeaponType::Grenade);

        game.cycle_weapon(-1);
        assert_eq!(game.selected_weapon, WeaponType::Bazooka);
    }

    #[test]
    fn test_fire_power_charging() {
        let mut game = Game::new(2, 1, 12345);
        game.start();

        game.handle_input(GameInput::Fire);
        assert!(game.charging);
        assert_eq!(game.fire_power, 0);

        // Simulate holding fire
        for _ in 0..50 {
            game.update();
        }

        assert!(game.fire_power > 0);
    }

    #[test]
    fn test_fire_release() {
        let mut game = Game::new(2, 1, 12345);
        game.start();

        game.handle_input(GameInput::Fire);
        for _ in 0..30 {
            game.update();
        }
        game.release_fire();

        assert!(!game.charging);
        assert_eq!(game.phase, GamePhase::Firing);
    }

    // ========================================================================
    // Utility tests
    // ========================================================================

    #[test]
    fn test_turn_seconds() {
        let mut game = Game::new(2, 1, 12345);
        game.start();

        assert_eq!(game.turn_seconds(), 45);

        game.turn_timer = 120; // 2 seconds
        assert_eq!(game.turn_seconds(), 2);
    }

    #[test]
    fn test_active_worm() {
        let game = Game::new(2, 1, 12345);
        let worm = game.active_worm();
        assert!(worm.is_some());
    }
}
