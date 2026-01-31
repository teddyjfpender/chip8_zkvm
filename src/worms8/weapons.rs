//! WORMS-8 Weapons System - Projectiles, physics, and weapon definitions.
//!
//! This module implements the full arsenal of weapons available in WORMS-8,
//! along with projectile physics simulation.
//!
//! # Weapon Categories
//!
//! ## Ballistic Weapons
//! Affected by gravity and wind, requiring trajectory prediction.
//!
//! | Weapon       | Damage | Radius | Bounce | Fuse   | Description              |
//! |--------------|--------|--------|--------|--------|--------------------------|
//! | Bazooka      | 50     | 30     | No     | Impact | Standard rocket          |
//! | Grenade      | 50     | 35     | Yes    | 3 sec  | Bounces before exploding |
//! | Dynamite     | 75     | 45     | No     | 5 sec  | Powerful placed charge   |
//! | ClusterBomb  | 25×5   | 20     | Yes    | 2 sec  | Splits into fragments    |
//! | AirStrike    | 30×5   | 25     | No     | Impact | Missiles from above      |
//!
//! ## Hitscan Weapons
//! Instant hit with no travel time, unaffected by wind.
//!
//! | Weapon  | Damage | Shots | Description                  |
//! |---------|--------|-------|------------------------------|
//! | Shotgun | 25     | 2     | Two instant shots            |
//! | Uzi     | 10     | 10    | Rapid fire with knockback    |
//!
//! ## Utility Weapons
//! Special purpose tools and movement aids.
//!
//! | Weapon    | Effect                                    |
//! |-----------|-------------------------------------------|
//! | Blowtorch | Dig horizontally through terrain          |
//! | Drill     | Dig downward through terrain              |
//! | Teleport  | Instant relocation (no damage)            |
//!
//! # Projectile Physics
//!
//! Projectiles use fixed-point math (8.8 format) for sub-pixel precision:
//!
//! ```text
//! Position: x, y in pixels × 256
//! Velocity: vx, vy in sub-pixels (4.4 format)
//! ```
//!
//! ## Gravity
//!
//! Ballistic projectiles accelerate downward at 1 pixel/frame²:
//!
//! ```text
//! vy += GRAVITY (each frame)
//! Terminal velocity: ±2048 sub-pixels/frame
//! ```
//!
//! ## Wind
//!
//! Wind affects horizontal velocity of ballistic projectiles:
//!
//! ```text
//! vx += wind × 4 (each frame)
//! Wind range: -5 to +5
//! ```
//!
//! ## Bounce
//!
//! Grenades and cluster bombs bounce with elasticity:
//!
//! ```text
//! new_v = -old_v × elasticity / 256
//! Grenade elasticity: 180 (70% bounce)
//! ClusterBomb elasticity: 150 (59% bounce)
//! ```
//!
//! # Collision Detection
//!
//! Projectiles use Bresenham line algorithm for path collision:
//!
//! 1. Calculate movement from old to new position
//! 2. Check each pixel along the path for terrain collision
//! 3. On collision: bounce (if applicable) or detonate
//! 4. Out of bounds: deactivate without explosion
//!
//! # Explosion Effects
//!
//! When a projectile detonates:
//!
//! 1. **Terrain Destruction**: Circular crater based on radius
//! 2. **Worm Damage**: Distance-based falloff from explosion center
//! 3. **Knockback**: Pushes worms away from explosion
//! 4. **Collapse**: Trigger terrain gravity in affected area
//!
//! # Example
//!
//! ```
//! use chip8_stwo_vm::worms8::weapons::{ProjectileManager, WeaponType};
//! use chip8_stwo_vm::worms8::terrain::Terrain;
//! use chip8_stwo_vm::worms8::worm::WormTeams;
//!
//! let mut manager = ProjectileManager::new();
//! let mut terrain = Terrain::default();
//! let mut worms = WormTeams::new(2, 1);
//!
//! // Fire a bazooka at 45° angle with 50 power
//! manager.fire(100, 50, 32, 50, WeaponType::Bazooka, 0);
//!
//! // Set wind
//! manager.set_wind(3);
//!
//! // Update physics each frame
//! while manager.has_active() {
//!     manager.update(&mut terrain, &mut worms);
//!
//!     // Check for explosions this frame
//!     for explosion in &manager.explosions {
//!         println!("Boom at ({}, {}), destroyed {} pixels",
//!                  explosion.x, explosion.y, explosion.terrain_destroyed);
//!     }
//! }
//! ```
//!
//! # Angles
//!
//! Angles use 0-255 scale (not degrees):
//!
//! | Value | Degrees | Direction |
//! |-------|---------|-----------|
//! | 0     | 0°      | Right     |
//! | 64    | 90°     | Up        |
//! | 128   | 180°    | Left      |
//! | 192   | 270°    | Down      |

use super::terrain::Terrain;
use super::worm::WormTeams;

/// Gravity constant for projectiles (pixels per frame^2).
pub const GRAVITY: i16 = 1;
/// Default wind strength range.
pub const MAX_WIND: i16 = 5;

/// Weapon types available in the game.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeaponType {
    /// Standard rocket, affected by wind.
    Bazooka,
    /// Bouncing explosive with timer.
    Grenade,
    /// Placed explosive with long fuse.
    Dynamite,
    /// Multiple small bombs.
    ClusterBomb,
    /// Two instant hit-scan shots.
    Shotgun,
    /// Rapid fire with knockback.
    Uzi,
    /// Missiles from above.
    AirStrike,
    /// Dig through terrain horizontally.
    Blowtorch,
    /// Dig downward.
    Drill,
    /// Instant teleport.
    Teleport,
}

impl WeaponType {
    /// Get the base damage for this weapon.
    pub fn damage(self) -> u8 {
        match self {
            WeaponType::Bazooka => 50,
            WeaponType::Grenade => 50,
            WeaponType::Dynamite => 75,
            WeaponType::ClusterBomb => 25,
            WeaponType::Shotgun => 25,
            WeaponType::Uzi => 10,
            WeaponType::AirStrike => 30,
            WeaponType::Blowtorch => 5,
            WeaponType::Drill => 5,
            WeaponType::Teleport => 0,
        }
    }

    /// Get the explosion radius for this weapon.
    pub fn radius(self) -> i16 {
        match self {
            WeaponType::Bazooka => 30,
            WeaponType::Grenade => 35,
            WeaponType::Dynamite => 45,
            WeaponType::ClusterBomb => 20,
            WeaponType::Shotgun => 10,
            WeaponType::Uzi => 5,
            WeaponType::AirStrike => 25,
            WeaponType::Blowtorch => 3,
            WeaponType::Drill => 2,
            WeaponType::Teleport => 0,
        }
    }

    /// Check if weapon is affected by gravity.
    pub fn has_gravity(self) -> bool {
        match self {
            WeaponType::Bazooka => true,
            WeaponType::Grenade => true,
            WeaponType::Dynamite => true, // Thrown like grenade
            WeaponType::ClusterBomb => true,
            WeaponType::Shotgun => false, // Hitscan
            WeaponType::Uzi => false, // Hitscan
            WeaponType::AirStrike => true,
            WeaponType::Blowtorch => false,
            WeaponType::Drill => false,
            WeaponType::Teleport => false,
        }
    }

    /// Check if weapon is affected by wind.
    pub fn has_wind(self) -> bool {
        match self {
            WeaponType::Bazooka => true,
            WeaponType::Grenade => true,
            WeaponType::Dynamite => true, // Thrown like grenade
            WeaponType::ClusterBomb => true,
            WeaponType::AirStrike => true,
            _ => false,
        }
    }

    /// Get bounce elasticity (0 = no bounce, 256 = perfect bounce).
    pub fn bounce(self) -> u8 {
        match self {
            WeaponType::Grenade => 180, // Bouncy
            WeaponType::ClusterBomb => 150,
            _ => 0, // No bounce
        }
    }

    /// Get fuse time in frames (0 = explode on contact).
    pub fn fuse(self) -> u16 {
        match self {
            WeaponType::Grenade => 180, // 3 seconds at 60fps
            WeaponType::Dynamite => 300, // 5 seconds
            WeaponType::ClusterBomb => 120, // 2 seconds
            _ => 0, // Contact explosive
        }
    }

    /// Check if this is a hitscan weapon.
    pub fn is_hitscan(self) -> bool {
        matches!(self, WeaponType::Shotgun | WeaponType::Uzi)
    }

    /// Get number of shots/projectiles.
    pub fn shot_count(self) -> u8 {
        match self {
            WeaponType::Shotgun => 2,
            WeaponType::Uzi => 10,
            WeaponType::AirStrike => 5,
            WeaponType::ClusterBomb => 5, // Splits into 5
            _ => 1,
        }
    }
}

/// Active projectile in the game world.
#[derive(Clone, Debug)]
pub struct Projectile {
    /// X position (sub-pixel precision, 8.8 fixed point).
    pub x: i32,
    /// Y position (sub-pixel precision).
    pub y: i32,
    /// X velocity (sub-pixel).
    pub vx: i32,
    /// Y velocity (sub-pixel).
    pub vy: i32,
    /// Weapon type (determines behavior).
    pub weapon: WeaponType,
    /// Remaining fuse time (0 = explode on contact).
    pub fuse: u16,
    /// Team that fired this projectile.
    pub team: u8,
    /// Whether projectile is active.
    pub active: bool,
}

impl Projectile {
    /// Create a new projectile.
    pub fn new(x: i16, y: i16, vx: i16, vy: i16, weapon: WeaponType, team: u8) -> Self {
        Self {
            x: (x as i32) << 8,
            y: (y as i32) << 8,
            vx: (vx as i32) << 4, // Lower precision for velocity
            vy: (vy as i32) << 4,
            weapon,
            fuse: weapon.fuse(),
            team,
            active: true,
        }
    }

    /// Get pixel position.
    pub fn pixel_pos(&self) -> (i16, i16) {
        ((self.x >> 8) as i16, (self.y >> 8) as i16)
    }

    /// Update projectile physics, returns true if should detonate.
    pub fn update(&mut self, terrain: &Terrain, wind: i16) -> bool {
        if !self.active {
            return false;
        }

        // Decrement fuse FIRST (before physics) so bouncing projectiles still tick down
        if self.fuse > 0 {
            self.fuse -= 1;
            if self.fuse == 0 {
                return true; // Fuse expired - detonate
            }
        }

        // Apply gravity
        if self.weapon.has_gravity() {
            self.vy += (GRAVITY as i32) << 4;
        }

        // Apply wind
        if self.weapon.has_wind() {
            self.vx += (wind as i32) << 2;
        }

        // Terminal velocity
        self.vy = self.vy.clamp(-2048, 2048);
        self.vx = self.vx.clamp(-2048, 2048);

        // Store old position for collision detection
        let (old_x, old_y) = self.pixel_pos();

        // Move
        self.x += self.vx;
        self.y += self.vy;

        let (new_x, new_y) = self.pixel_pos();

        // Check terrain collision along path
        if self.check_collision(old_x, old_y, new_x, new_y, terrain) {
            if self.weapon.bounce() > 0 {
                // Bounce - don't detonate yet
                self.bounce();
                return false;
            } else {
                // Contact explosive - detonate on impact
                return true;
            }
        }

        // Check out of bounds
        if new_x < 0 || new_x >= terrain.width as i16 ||
           new_y < 0 || new_y >= terrain.height as i16 {
            self.active = false;
            return false; // Deactivate without explosion
        }

        false
    }

    /// Check collision along a line.
    fn check_collision(&self, x1: i16, y1: i16, x2: i16, y2: i16, terrain: &Terrain) -> bool {
        // Bresenham line for collision detection
        let dx = (x2 - x1).abs();
        let dy = -(y2 - y1).abs();
        let sx = if x1 < x2 { 1 } else { -1 };
        let sy = if y1 < y2 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut x = x1;
        let mut y = y1;

        loop {
            if x >= 0 && y >= 0 &&
               (x as usize) < terrain.width && (y as usize) < terrain.height {
                if terrain.is_solid(x as usize, y as usize) {
                    return true;
                }
            }

            if x == x2 && y == y2 {
                break;
            }

            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }

        false
    }

    /// Apply bounce physics.
    fn bounce(&mut self) {
        let elasticity = self.weapon.bounce() as i32;
        // Simple bounce: reverse and scale velocity
        self.vx = -self.vx * elasticity / 256;
        self.vy = -self.vy * elasticity / 256;

        // Friction
        self.vx = self.vx * 9 / 10;
    }

    /// Detonate the projectile, affecting terrain and worms.
    pub fn detonate(&mut self, terrain: &mut Terrain, worms: &mut WormTeams) -> ExplosionResult {
        self.active = false;
        let (x, y) = self.pixel_pos();

        // Destroy terrain
        let destroyed = terrain.explode(x as i32, y as i32, self.weapon.radius() as i32, 10);

        // Damage worms
        worms.apply_explosion(
            x, y,
            self.weapon.radius(),
            self.weapon.damage(),
            self.weapon.radius() / 2, // Knockback proportional to radius
        );

        // Collapse terrain in affected area
        let x_start = (x - self.weapon.radius()).max(0) as usize;
        let x_end = (x + self.weapon.radius()).min(terrain.width as i16 - 1) as usize;
        terrain.collapse_range(x_start, x_end);

        ExplosionResult {
            x,
            y,
            radius: self.weapon.radius(),
            terrain_destroyed: destroyed,
        }
    }
}

/// Result of an explosion.
#[derive(Clone, Debug)]
pub struct ExplosionResult {
    /// Center X.
    pub x: i16,
    /// Center Y.
    pub y: i16,
    /// Explosion radius.
    pub radius: i16,
    /// Pixels of terrain destroyed.
    pub terrain_destroyed: usize,
}

/// Visual tracer for hitscan weapons.
#[derive(Clone, Debug)]
pub struct Tracer {
    /// Start X position.
    pub x1: i16,
    /// Start Y position.
    pub y1: i16,
    /// End X position.
    pub x2: i16,
    /// End Y position.
    pub y2: i16,
    /// Frames remaining to display.
    pub ttl: u8,
    /// Weapon type for coloring.
    pub weapon: WeaponType,
}

/// Manages all active projectiles.
#[derive(Clone, Debug, Default)]
pub struct ProjectileManager {
    /// Active projectiles.
    pub projectiles: Vec<Projectile>,
    /// Current wind strength (-MAX_WIND to +MAX_WIND).
    pub wind: i16,
    /// Pending explosions for this frame.
    pub explosions: Vec<ExplosionResult>,
    /// Active tracers for hitscan weapons.
    pub tracers: Vec<Tracer>,
}

impl ProjectileManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fire a projectile.
    pub fn fire(&mut self, x: i16, y: i16, angle: u8, power: u8, weapon: WeaponType, team: u8) {
        let angle_rad = (angle as f32) * std::f32::consts::PI * 2.0 / 256.0;
        let vx = (angle_rad.cos() * power as f32) as i16;
        let vy = -(angle_rad.sin() * power as f32) as i16;

        self.projectiles.push(Projectile::new(x, y, vx, vy, weapon, team));
    }

    /// Fire a hitscan weapon (instant).
    /// Shotgun fires 2 shots with spread, Uzi fires 10 shots with more spread.
    /// Creates visual tracers for each shot.
    pub fn fire_hitscan(&mut self, x: i16, y: i16, angle: u8, weapon: WeaponType, terrain: &mut Terrain, worms: &mut WormTeams) {
        let shot_count = weapon.shot_count();
        let spread = match weapon {
            WeaponType::Shotgun => 8, // +/- 8 angle units spread
            WeaponType::Uzi => 12,    // +/- 12 angle units spread (less accurate)
            _ => 0,
        };

        for shot in 0..shot_count {
            // Calculate spread for this shot
            let angle_offset = if shot_count > 1 && spread > 0 {
                let range = spread as i16 * 2;
                let offset = (shot as i16 * range / (shot_count as i16 - 1).max(1)) - spread as i16;
                offset
            } else {
                0
            };

            let adjusted_angle = (angle as i16 + angle_offset).rem_euclid(256) as u8;
            let angle_rad = (adjusted_angle as f32) * std::f32::consts::PI * 2.0 / 256.0;
            let dx = angle_rad.cos();
            let dy = -angle_rad.sin();

            // Ray march to find hit point (use terrain diagonal as max)
            let mut dist = 0.0f32;
            let max_dist = ((terrain.width * terrain.width + terrain.height * terrain.height) as f32).sqrt();
            let mut end_x = x;
            let mut end_y = y;

            while dist < max_dist {
                let px = x + (dx * dist) as i16;
                let py = y + (dy * dist) as i16;
                end_x = px;
                end_y = py;

                if px < 0 || py < 0 || px >= terrain.width as i16 || py >= terrain.height as i16 {
                    break;
                }

                // Check terrain hit
                if terrain.is_solid(px as usize, py as usize) {
                    let destroyed = terrain.explode(px as i32, py as i32, weapon.radius() as i32, 10);
                    terrain.collapse_range(
                        (px - weapon.radius()).max(0) as usize,
                        (px + weapon.radius()).min(terrain.width as i16 - 1) as usize,
                    );
                    self.explosions.push(ExplosionResult {
                        x: px,
                        y: py,
                        radius: weapon.radius(),
                        terrain_destroyed: destroyed,
                    });
                    worms.apply_explosion(px, py, weapon.radius(), weapon.damage(), weapon.radius() / 2);
                    break;
                }

                // Check worm hit
                if let Some(idx) = worms.worm_at(px, py) {
                    worms.worms[idx].damage(weapon.damage());
                    break;
                }

                dist += 1.0;
            }

            // Add visual tracer
            self.tracers.push(Tracer {
                x1: x,
                y1: y,
                x2: end_x,
                y2: end_y,
                ttl: match weapon {
                    WeaponType::Shotgun => 8,  // Shotgun tracers last 8 frames
                    WeaponType::Uzi => 4,      // Uzi tracers last 4 frames (rapid fire look)
                    _ => 6,
                },
                weapon,
            });
        }
    }

    /// Update all projectiles and tracers.
    pub fn update(&mut self, terrain: &mut Terrain, worms: &mut WormTeams) {
        self.explosions.clear();

        // Collect fragments to spawn (can't modify projectiles while iterating)
        let mut fragments: Vec<Projectile> = Vec::new();

        for proj in &mut self.projectiles {
            if proj.update(terrain, self.wind) {
                let (x, y) = proj.pixel_pos();
                let team = proj.team;

                // Cluster bomb spawns 5 fragments in a spread pattern
                if proj.weapon == WeaponType::ClusterBomb {
                    for i in 0..5 {
                        // Spread velocities scaled to match normal projectiles
                        // i=0: far left, i=2: center, i=4: far right
                        let spread = (i as i16 - 2) * 15; // -30, -15, 0, 15, 30
                        let vx = spread;
                        let vy = -25 - (i as i16 % 3) * 5; // Strong upward: -25 to -35

                        let mut fragment = Projectile::new(
                            x, y - 2,
                            vx, vy,
                            WeaponType::Grenade, // Fragments act like small grenades
                            team,
                        );
                        fragment.fuse = 90; // 1.5 second fuse for fragments
                        fragments.push(fragment);
                    }
                }

                let result = proj.detonate(terrain, worms);
                self.explosions.push(result);
            }
        }

        // Add fragments
        self.projectiles.extend(fragments);

        // Remove inactive projectiles
        self.projectiles.retain(|p| p.active);

        // Update tracers (decrement TTL)
        for tracer in &mut self.tracers {
            tracer.ttl = tracer.ttl.saturating_sub(1);
        }
        // Remove expired tracers
        self.tracers.retain(|t| t.ttl > 0);
    }

    /// Check if any projectiles or tracers are active.
    pub fn has_active(&self) -> bool {
        !self.projectiles.is_empty() || !self.tracers.is_empty()
    }

    /// Set wind for the turn.
    pub fn set_wind(&mut self, wind: i16) {
        self.wind = wind.clamp(-MAX_WIND, MAX_WIND);
    }

    /// Randomize wind.
    pub fn randomize_wind(&mut self, rng: &mut impl FnMut() -> u32) {
        let raw = (rng() % ((MAX_WIND * 2 + 1) as u32)) as i16;
        self.wind = raw - MAX_WIND;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================================================
    // WeaponType tests
    // ========================================================================

    #[test]
    fn test_weapon_damage() {
        assert_eq!(WeaponType::Bazooka.damage(), 50);
        assert_eq!(WeaponType::Dynamite.damage(), 75);
        assert_eq!(WeaponType::Teleport.damage(), 0);
    }

    #[test]
    fn test_weapon_radius() {
        assert!(WeaponType::Dynamite.radius() > WeaponType::Bazooka.radius());
        assert_eq!(WeaponType::Teleport.radius(), 0);
    }

    #[test]
    fn test_weapon_gravity() {
        assert!(WeaponType::Bazooka.has_gravity());
        assert!(WeaponType::Grenade.has_gravity());
        assert!(!WeaponType::Shotgun.has_gravity());
    }

    #[test]
    fn test_weapon_wind() {
        assert!(WeaponType::Bazooka.has_wind());
        assert!(WeaponType::Dynamite.has_wind()); // Dynamite is thrown like grenade
        assert!(!WeaponType::Shotgun.has_wind()); // Hitscan not affected
    }

    #[test]
    fn test_weapon_bounce() {
        assert!(WeaponType::Grenade.bounce() > 0);
        assert_eq!(WeaponType::Bazooka.bounce(), 0);
    }

    #[test]
    fn test_weapon_fuse() {
        assert!(WeaponType::Grenade.fuse() > 0);
        assert_eq!(WeaponType::Bazooka.fuse(), 0);
    }

    #[test]
    fn test_weapon_hitscan() {
        assert!(WeaponType::Shotgun.is_hitscan());
        assert!(WeaponType::Uzi.is_hitscan());
        assert!(!WeaponType::Bazooka.is_hitscan());
    }

    // ========================================================================
    // Projectile tests
    // ========================================================================

    #[test]
    fn test_projectile_new() {
        let proj = Projectile::new(100, 50, 10, -5, WeaponType::Bazooka, 0);
        assert_eq!(proj.pixel_pos(), (100, 50));
        assert!(proj.active);
        assert_eq!(proj.team, 0);
    }

    #[test]
    fn test_projectile_gravity() {
        let mut proj = Projectile::new(100, 50, 10, 0, WeaponType::Bazooka, 0);
        let terrain = Terrain::new(320, 200);

        // Update several times
        for _ in 0..10 {
            proj.update(&terrain, 0);
        }

        // Should have fallen
        let (_, y) = proj.pixel_pos();
        assert!(y > 50, "Projectile should fall due to gravity");
    }

    #[test]
    fn test_projectile_wind() {
        let mut proj = Projectile::new(100, 50, 0, 0, WeaponType::Bazooka, 0);
        let terrain = Terrain::new(320, 200);

        // Update with positive wind
        for _ in 0..20 {
            proj.update(&terrain, 5);
        }

        // Should have moved right
        let (x, _) = proj.pixel_pos();
        assert!(x > 100, "Projectile should drift with wind");
    }

    #[test]
    fn test_dynamite_affected_by_wind() {
        let mut proj = Projectile::new(100, 50, 10, -10, WeaponType::Dynamite, 0);
        let terrain = Terrain::new(320, 200);

        let (old_x, _) = proj.pixel_pos();
        for _ in 0..20 {
            proj.update(&terrain, 5); // Positive wind pushes right
        }
        let (new_x, _) = proj.pixel_pos();

        // Dynamite is thrown like grenade - affected by wind
        assert!(new_x > old_x, "Dynamite should be affected by wind");
    }

    #[test]
    fn test_projectile_collision() {
        let mut terrain = Terrain::new(320, 200);
        // Wall at x=150
        for y in 0..200 {
            terrain.set(150, y, super::super::terrain::Material::Dirt);
        }

        let mut proj = Projectile::new(100, 100, 20, 0, WeaponType::Bazooka, 0);

        // Update until collision or out of bounds
        let mut detonated = false;
        for _ in 0..50 {
            if proj.update(&terrain, 0) {
                detonated = true;
                break;
            }
        }

        assert!(detonated, "Projectile should detonate on terrain collision");
    }

    #[test]
    fn test_projectile_bounce() {
        let mut terrain = Terrain::new(320, 200);
        // Ground at y=150
        for x in 0..320 {
            terrain.set(x, 150, super::super::terrain::Material::Dirt);
        }

        let mut proj = Projectile::new(100, 100, 0, 10, WeaponType::Grenade, 0);

        // Should bounce, not detonate immediately
        let mut bounced = false;
        for _ in 0..100 {
            if proj.update(&terrain, 0) {
                break; // Detonated
            }
            // Check if velocity reversed (bounced)
            if proj.vy < 0 {
                bounced = true;
                break;
            }
        }

        assert!(bounced || proj.fuse == 0, "Grenade should bounce or expire");
    }

    #[test]
    fn test_projectile_fuse_expires() {
        let mut proj = Projectile::new(100, 50, 0, 0, WeaponType::Grenade, 0);
        let terrain = Terrain::new(320, 200);

        // Fast forward fuse
        proj.fuse = 2;

        let d1 = proj.update(&terrain, 0);
        assert!(!d1, "Should not detonate yet");
        assert_eq!(proj.fuse, 1);

        let d2 = proj.update(&terrain, 0);
        assert!(d2, "Should detonate when fuse hits 0");
    }

    #[test]
    fn test_projectile_out_of_bounds() {
        let mut proj = Projectile::new(10, 100, -20, 0, WeaponType::Bazooka, 0);
        let terrain = Terrain::new(320, 200);

        // Update until out of bounds
        for _ in 0..20 {
            proj.update(&terrain, 0);
        }

        assert!(!proj.active, "Projectile should deactivate when out of bounds");
    }

    // ========================================================================
    // Detonation tests
    // ========================================================================

    #[test]
    fn test_detonate_destroys_terrain() {
        let mut terrain = Terrain::new(320, 200);
        // Fill area with dirt
        for y in 80..120 {
            for x in 80..120 {
                terrain.set(x, y, super::super::terrain::Material::Dirt);
            }
        }

        let mut worms = WormTeams::new(2, 1);
        let mut proj = Projectile::new(100, 100, 0, 0, WeaponType::Bazooka, 0);

        let result = proj.detonate(&mut terrain, &mut worms);

        assert!(result.terrain_destroyed > 0);
        assert!(!proj.active);
    }

    #[test]
    fn test_detonate_damages_worms() {
        let mut terrain = Terrain::new(320, 200);
        let mut worms = WormTeams::new(2, 1);
        worms.add_worm(105, 95, 0); // Close to explosion

        let mut proj = Projectile::new(100, 100, 0, 0, WeaponType::Bazooka, 1);
        proj.detonate(&mut terrain, &mut worms);

        assert!(worms.worms[0].health < 100, "Worm should be damaged");
    }

    // ========================================================================
    // ProjectileManager tests
    // ========================================================================

    #[test]
    fn test_manager_fire() {
        let mut mgr = ProjectileManager::new();
        mgr.fire(100, 50, 64, 20, WeaponType::Bazooka, 0);

        assert!(mgr.has_active());
        assert_eq!(mgr.projectiles.len(), 1);
    }

    #[test]
    fn test_manager_update_removes_inactive() {
        let mut mgr = ProjectileManager::new();
        let mut terrain = Terrain::new(320, 200);
        let mut worms = WormTeams::new(2, 1);

        // Fire projectile going out of bounds
        mgr.fire(10, 100, 128, 50, WeaponType::Bazooka, 0); // Going left

        // Update until out of bounds
        for _ in 0..50 {
            mgr.update(&mut terrain, &mut worms);
        }

        assert!(!mgr.has_active());
    }

    #[test]
    fn test_manager_wind() {
        let mut mgr = ProjectileManager::new();
        mgr.set_wind(3);
        assert_eq!(mgr.wind, 3);

        mgr.set_wind(100); // Over max
        assert_eq!(mgr.wind, MAX_WIND);

        mgr.set_wind(-100); // Under min
        assert_eq!(mgr.wind, -MAX_WIND);
    }

    #[test]
    fn test_manager_randomize_wind() {
        let mut mgr = ProjectileManager::new();
        let mut counter = 0u32;
        mgr.randomize_wind(&mut || {
            counter += 1;
            counter * 12345
        });

        assert!(mgr.wind >= -MAX_WIND && mgr.wind <= MAX_WIND);
    }
}
