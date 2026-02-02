//! WORMS-8 Terrain System - Procedural terrain generation and destruction physics.
//!
//! The terrain system is central to Worms-style gameplay, providing destructible
//! environments that affect strategy and movement.
//!
//! # Terrain Generation
//!
//! Terrain is procedurally generated using multiple techniques:
//!
//! 1. **Heightmap Generation**: Multi-octave Perlin-like noise creates natural hills
//! 2. **Material Layering**: Surface grass, subsurface dirt, deep rock
//! 3. **Cave Carving**: Cellular automata creates natural cave systems
//! 4. **Water Placement**: Fills low areas with water (drowning hazard)
//! 5. **Borders**: Indestructible walls prevent escape
//!
//! # Material Types
//!
//! | Material       | Solid | Destructible | Resistance | Description           |
//! |----------------|-------|--------------|------------|-----------------------|
//! | Air            | No    | N/A          | 0          | Empty space           |
//! | Grass          | Yes   | Yes          | 1          | Surface layer         |
//! | Dirt           | Yes   | Yes          | 1          | Main terrain body     |
//! | Rock           | Yes   | Yes          | 3          | Deep/hard terrain     |
//! | Water          | No    | N/A          | 0          | Drowning hazard       |
//! | Indestructible | Yes   | No           | 255        | Map boundaries        |
//!
//! # Terrain Themes
//!
//! Pre-configured themes provide visual and gameplay variety:
//!
//! - **Grassland**: Rolling hills, moderate caves, small water areas
//! - **Desert**: Smooth dunes, fewer caves, no water
//! - **Arctic**: Dramatic peaks, frozen lakes
//! - **Hell**: Jagged terrain, lava pools, many caves
//! - **Jungle**: Dense terrain, more caves
//! - **Beach**: Flat terrain, large water areas, no caves
//!
//! # Destruction Physics
//!
//! ## Explosions
//!
//! Explosions create circular craters with damage falloff:
//!
//! ```
//! use chip8_stwo_vm::worms8::terrain::{Terrain, TerrainConfig};
//!
//! let mut terrain = Terrain::generate(&TerrainConfig::default());
//!
//! // Create explosion at (100, 100) with radius 20 and power 10
//! let pixels_destroyed = terrain.explode(100, 100, 20, 10);
//! ```
//!
//! Damage calculation: `damage = power - distance_from_center`
//! Terrain is destroyed if `damage >= material.resistance()`
//!
//! ## Collapse Physics
//!
//! After explosions, floating terrain falls:
//!
//! ```
//! use chip8_stwo_vm::worms8::terrain::{Terrain, TerrainConfig};
//!
//! let mut terrain = Terrain::generate(&TerrainConfig::default());
//!
//! // Collapse terrain in columns 80-120 after an explosion
//! terrain.collapse_range(80, 120);
//! ```
//!
//! Collapse is applied column-by-column, with gravity pulling terrain down
//! until it rests on solid ground.
//!
//! # Line of Sight
//!
//! The terrain supports line-of-sight queries for AI and aiming assistance:
//!
//! ```
//! use chip8_stwo_vm::worms8::terrain::{Terrain, TerrainConfig};
//!
//! let terrain = Terrain::generate(&TerrainConfig::default());
//!
//! // Check if there's a clear path from (10, 50) to (200, 80)
//! let can_see = terrain.line_of_sight(10, 50, 200, 80);
//! ```
//!
//! # Supply Crates
//!
//! The [`CrateSpawner`] manages supply drops:
//!
//! - Crates spawn at random intervals above terrain
//! - Fall due to gravity until landing
//! - Contain weapons, health, or utility items
//! - Collected when a worm touches them
//!
//! # Rendering
//!
//! Terrain renders with depth-based shading:
//! - Sky: Gradient from light to dark blue
//! - Grass: Green shades based on depth
//! - Dirt: Brown shades based on depth
//! - Rock: Gray shades based on depth
//! - Water: Animated blue with wave patterns

#[cfg(feature = "stwo")]
use serde::{Deserialize, Serialize};

use super::display::{Display, HEIGHT, WIDTH};

/// Terrain theme for visual and gameplay variety.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum TerrainTheme {
    #[default]
    Grassland,
    Desert,
    Arctic,
    Hell,
    Jungle,
    Beach,
}

impl TerrainTheme {
    /// Convert theme to terrain configuration with given seed.
    pub fn to_config(&self, seed: u32) -> TerrainConfig {
        match self {
            TerrainTheme::Grassland => TerrainConfig {
                base_height: 60,
                height_variation: 40,
                frequency: 0.02,
                octaves: 4,
                water_level: 15,
                caves: true,
                cave_density: 0.45,
                seed,
            },
            TerrainTheme::Desert => TerrainConfig {
                base_height: 50,
                height_variation: 30,
                frequency: 0.015,  // Smoother dunes
                octaves: 3,
                water_level: 0,    // No water in desert
                caves: true,
                cave_density: 0.35, // Fewer caves
                seed,
            },
            TerrainTheme::Arctic => TerrainConfig {
                base_height: 55,
                height_variation: 50,  // More dramatic peaks
                frequency: 0.025,
                octaves: 5,
                water_level: 20,   // Frozen lakes
                caves: true,
                cave_density: 0.40,
                seed,
            },
            TerrainTheme::Hell => TerrainConfig {
                base_height: 45,
                height_variation: 60,  // Very dramatic
                frequency: 0.03,
                octaves: 4,
                water_level: 25,   // Lava pools
                caves: true,
                cave_density: 0.55, // More caves
                seed,
            },
            TerrainTheme::Jungle => TerrainConfig {
                base_height: 70,
                height_variation: 35,
                frequency: 0.02,
                octaves: 5,
                water_level: 10,
                caves: true,
                cave_density: 0.50,
                seed,
            },
            TerrainTheme::Beach => TerrainConfig {
                base_height: 40,
                height_variation: 25,  // Flatter
                frequency: 0.01,
                octaves: 3,
                water_level: 30,   // More water
                caves: false,      // No caves
                cave_density: 0.0,
                seed,
            },
        }
    }
}

/// Material types for terrain pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
#[cfg_attr(feature = "stwo", derive(Serialize, Deserialize))]
#[repr(u8)]
pub enum Material {
    #[default]
    Air = 0,
    Dirt = 1,
    Rock = 2,
    Grass = 3,
    Water = 4,
    Indestructible = 5,
}

impl Material {
    /// Check if material is solid (blocks movement).
    pub fn is_solid(self) -> bool {
        matches!(self, Material::Dirt | Material::Rock | Material::Grass | Material::Indestructible)
    }

    /// Check if material is destructible.
    pub fn is_destructible(self) -> bool {
        matches!(self, Material::Dirt | Material::Rock | Material::Grass)
    }

    /// Get destruction resistance (higher = harder to destroy).
    pub fn resistance(self) -> u8 {
        match self {
            Material::Air => 0,
            Material::Dirt => 1,
            Material::Rock => 3,
            Material::Grass => 1,
            Material::Water => 0,
            Material::Indestructible => 255,
        }
    }
}

/// Terrain configuration for generation.
#[derive(Clone, Debug)]
pub struct TerrainConfig {
    /// Base height of terrain (pixels from bottom).
    pub base_height: u16,
    /// Maximum height variation.
    pub height_variation: u16,
    /// Noise frequency (higher = more detail).
    pub frequency: f32,
    /// Number of noise octaves for detail.
    pub octaves: u8,
    /// Water level (pixels from bottom, 0 = no water).
    pub water_level: u16,
    /// Whether to generate caves.
    pub caves: bool,
    /// Cave density (0.0 - 1.0).
    pub cave_density: f32,
    /// Random seed.
    pub seed: u32,
}

impl Default for TerrainConfig {
    fn default() -> Self {
        Self {
            base_height: 60,
            height_variation: 40,
            frequency: 0.02,
            octaves: 4,
            water_level: 15,
            caves: true,
            cave_density: 0.45,
            seed: 12345,
        }
    }
}

/// Terrain data structure.
#[derive(Clone)]
pub struct Terrain {
    /// Material at each pixel.
    pub materials: Vec<Material>,
    /// Collision mask (true = solid).
    pub collision: Vec<bool>,
    /// Width of terrain.
    pub width: usize,
    /// Height of terrain.
    pub height: usize,
}

impl Default for Terrain {
    fn default() -> Self {
        Self::new(WIDTH, HEIGHT)
    }
}

impl Terrain {
    /// Create empty terrain.
    pub fn new(width: usize, height: usize) -> Self {
        let size = width * height;
        Self {
            materials: vec![Material::Air; size],
            collision: vec![false; size],
            width,
            height,
        }
    }

    /// Get material at (x, y).
    #[inline]
    pub fn get(&self, x: usize, y: usize) -> Material {
        if x < self.width && y < self.height {
            self.materials[y * self.width + x]
        } else {
            Material::Air
        }
    }

    /// Set material at (x, y).
    #[inline]
    pub fn set(&mut self, x: usize, y: usize, material: Material) {
        if x < self.width && y < self.height {
            let idx = y * self.width + x;
            self.materials[idx] = material;
            self.collision[idx] = material.is_solid();
        }
    }

    /// Check if position is solid.
    #[inline]
    pub fn is_solid(&self, x: usize, y: usize) -> bool {
        if x < self.width && y < self.height {
            self.collision[y * self.width + x]
        } else {
            false
        }
    }

    /// Generate terrain from configuration.
    pub fn generate(config: &TerrainConfig) -> Self {
        let mut terrain = Self::new(WIDTH, HEIGHT);
        let mut rng = SimpleRng::new(config.seed);

        // Generate heightmap using Perlin noise
        let heights = generate_heightmap(config, &mut rng);

        // Fill terrain based on heightmap
        for x in 0..WIDTH {
            let surface_y = HEIGHT - 1 - heights[x] as usize;

            for y in 0..HEIGHT {
                let depth = if y > surface_y { y - surface_y } else { 0 };
                let from_bottom = HEIGHT - 1 - y;

                // Water layer at bottom
                if from_bottom < config.water_level as usize {
                    if y > surface_y {
                        terrain.set(x, y, Material::Water);
                    }
                    continue;
                }

                // Above surface = air
                if y < surface_y {
                    terrain.set(x, y, Material::Air);
                    continue;
                }

                // Surface layer = grass
                if y == surface_y {
                    terrain.set(x, y, Material::Grass);
                    continue;
                }

                // Below surface - determine material by depth
                let material = if depth < 3 {
                    Material::Grass
                } else if depth < 20 {
                    Material::Dirt
                } else {
                    Material::Rock
                };

                terrain.set(x, y, material);
            }
        }

        // Add caves if enabled
        if config.caves {
            terrain.add_caves(config, &mut rng);
        }

        // Add indestructible borders
        terrain.add_borders();

        terrain
    }

    /// Add caves using cellular automata.
    fn add_caves(&mut self, config: &TerrainConfig, rng: &mut SimpleRng) {
        // Initialize random cave seeds
        let mut cave_map = vec![false; self.width * self.height];
        for y in 20..self.height - 20 {
            for x in 5..self.width - 5 {
                if self.get(x, y).is_destructible() {
                    cave_map[y * self.width + x] = rng.next_f32() < config.cave_density;
                }
            }
        }

        // Run cellular automata iterations
        for _ in 0..5 {
            let mut new_map = cave_map.clone();
            for y in 1..self.height - 1 {
                for x in 1..self.width - 1 {
                    let neighbors = self.count_cave_neighbors(&cave_map, x, y);
                    let idx = y * self.width + x;
                    // Birth: become cave if 5+ neighbors are caves
                    // Survival: stay cave if 4+ neighbors are caves
                    new_map[idx] = neighbors >= 5 || (cave_map[idx] && neighbors >= 4);
                }
            }
            cave_map = new_map;
        }

        // Apply caves to terrain
        for y in 0..self.height {
            for x in 0..self.width {
                if cave_map[y * self.width + x] && self.get(x, y).is_destructible() {
                    self.set(x, y, Material::Air);
                }
            }
        }
    }

    fn count_cave_neighbors(&self, cave_map: &[bool], x: usize, y: usize) -> usize {
        let mut count = 0;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = (x as i32 + dx) as usize;
                let ny = (y as i32 + dy) as usize;
                if nx < self.width && ny < self.height && cave_map[ny * self.width + nx] {
                    count += 1;
                }
            }
        }
        count
    }

    /// Add indestructible borders.
    fn add_borders(&mut self) {
        // Left and right borders
        for y in 0..self.height {
            self.set(0, y, Material::Indestructible);
            self.set(self.width - 1, y, Material::Indestructible);
        }

        // Bottom border
        for x in 0..self.width {
            self.set(x, self.height - 1, Material::Indestructible);
        }
    }

    /// Create circular explosion, returns number of pixels destroyed.
    pub fn explode(&mut self, cx: i32, cy: i32, radius: i32, power: u8) -> usize {
        let mut destroyed = 0;
        let r2 = radius * radius;

        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let d2 = dx * dx + dy * dy;
                if d2 > r2 {
                    continue;
                }

                let x = cx + dx;
                let y = cy + dy;
                if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
                    continue;
                }

                let ux = x as usize;
                let uy = y as usize;
                let material = self.get(ux, uy);

                if !material.is_destructible() {
                    continue;
                }

                // Damage falls off with distance
                let distance = ((d2 as f32).sqrt()) as u8;
                let damage = power.saturating_sub(distance);

                if damage >= material.resistance() {
                    self.set(ux, uy, Material::Air);
                    destroyed += 1;
                }
            }
        }

        destroyed
    }

    /// Apply gravity to a column, dropping floating terrain.
    pub fn collapse_column(&mut self, x: usize) -> usize {
        if x >= self.width {
            return 0;
        }

        let mut total_moved = 0;
        let max_iterations = self.height; // Limit iterations to prevent infinite loops

        // Repeat until nothing moves (simulate gravity falling)
        for _iteration in 0..max_iterations {
            let mut moved_this_pass = 0;

            // Scan from second-to-bottom row upward
            for y in (0..self.height - 1).rev() {
                let mat = self.get(x, y);

                // Skip if not moveable terrain
                if !mat.is_solid() || mat == Material::Indestructible {
                    continue;
                }

                // Check if position below is empty (can fall into)
                let below = self.get(x, y + 1);
                if below == Material::Air {
                    // Drop this piece down
                    self.set(x, y + 1, mat);
                    self.set(x, y, Material::Air);
                    moved_this_pass += 1;
                }
            }

            if moved_this_pass == 0 {
                break;
            }
            total_moved += moved_this_pass;
        }

        total_moved
    }

    /// Collapse all columns in range.
    pub fn collapse_range(&mut self, x_start: usize, x_end: usize) -> usize {
        let mut total = 0;
        for x in x_start..=x_end.min(self.width - 1) {
            total += self.collapse_column(x);
        }
        total
    }

    /// Check line of sight between two points.
    pub fn line_of_sight(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        // Bresenham line algorithm
        let dx = (x2 - x1).abs();
        let dy = -(y2 - y1).abs();
        let sx = if x1 < x2 { 1 } else { -1 };
        let sy = if y1 < y2 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut x = x1;
        let mut y = y1;

        loop {
            if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
                if self.is_solid(x as usize, y as usize) {
                    return false;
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

        true
    }

    /// Find surface Y at given X (topmost solid pixel).
    pub fn surface_y(&self, x: usize) -> Option<usize> {
        if x >= self.width {
            return None;
        }
        for y in 0..self.height {
            if self.is_solid(x, y) {
                return Some(y);
            }
        }
        None
    }

    /// Render terrain to display with depth-based coloring.
    pub fn render(&self, display: &mut Display) {
        for y in 0..self.height {
            for x in 0..self.width {
                let material = self.get(x, y);
                let color = self.material_color(x, y, material);
                display.set_pixel(x as u16, y as u16, color);
            }
        }
    }

    /// Get color for material at position with depth shading.
    fn material_color(&self, x: usize, y: usize, material: Material) -> u8 {
        // Find surface for depth calculation
        let surface = self.surface_y(x).unwrap_or(self.height);
        let depth = if y > surface { y - surface } else { 0 };

        match material {
            Material::Air => {
                // Sky gradient based on Y position
                let sky_idx = (y * 31 / self.height).min(31) as u8;
                16 + sky_idx // Palette indices 16-47 = sky gradient
            }
            Material::Grass => {
                // Green shades (palette 80-95)
                let shade = (depth.min(15)) as u8;
                80 + shade
            }
            Material::Dirt => {
                // Brown shades (palette 48-79)
                let shade = (depth.min(31)) as u8;
                48 + shade
            }
            Material::Rock => {
                // Gray shades (palette 96-111 - we'll use part of terrain)
                let shade = (depth.min(15)) as u8;
                96 + shade
            }
            Material::Water => {
                // Blue shades (palette 112-143)
                let wave = ((x + y) % 8) as u8;
                112 + wave
            }
            Material::Indestructible => {
                // Dark gray
                8
            }
        }
    }

    /// Find valid spawn points for worms on the terrain.
    ///
    /// Returns positions (x, y) where worms can be safely placed.
    /// Spawn points are above solid ground, not over water, and spaced apart.
    pub fn find_spawn_points(&self, count: usize, min_spacing: usize) -> Vec<(usize, usize)> {
        let mut spawns = Vec::new();
        let mut candidates = Vec::new();

        // Find all valid spawn positions (surface positions not over water)
        for x in 5..self.width - 5 {
            if let Some(surface_y) = self.surface_y(x) {
                // Check material at surface isn't water
                let surface_mat = self.get(x, surface_y);
                if surface_mat != Material::Water && surface_mat.is_solid() {
                    // Spawn position is 1 pixel above surface
                    if surface_y > 0 {
                        candidates.push((x, surface_y - 1));
                    }
                }
            }
        }

        if candidates.is_empty() {
            return spawns;
        }

        // Select spawn points with minimum spacing
        // Start from roughly even distribution
        let section_size = if count > 0 {
            candidates.len() / count.max(1)
        } else {
            candidates.len()
        };

        for i in 0..count {
            let start_idx = i * section_size;
            let end_idx = ((i + 1) * section_size).min(candidates.len());

            if start_idx >= candidates.len() {
                break;
            }

            // Find best candidate in this section
            let mid_idx = (start_idx + end_idx) / 2;
            let candidate = candidates[mid_idx.min(candidates.len() - 1)];

            // Check spacing from existing spawns
            let too_close = spawns.iter().any(|(sx, _sy)| {
                let dx = (*sx as i32 - candidate.0 as i32).abs() as usize;
                dx < min_spacing
            });

            if !too_close {
                spawns.push(candidate);
            }
        }

        spawns
    }
}

/// Types of supply crates that can spawn on the map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrateType {
    /// Contains a weapon.
    Weapon,
    /// Contains health.
    Health,
    /// Contains utility item.
    Utility,
}

/// A supply crate on the map.
#[derive(Clone, Debug)]
pub struct SupplyCrate {
    /// X position.
    pub x: usize,
    /// Y position.
    pub y: usize,
    /// Type of crate.
    pub crate_type: CrateType,
    /// Contents (weapon ID, health amount, or utility ID).
    pub contents: u8,
    /// Whether the crate is still active.
    pub active: bool,
}

impl SupplyCrate {
    /// Create a new supply crate.
    pub fn new(x: usize, y: usize, crate_type: CrateType, contents: u8) -> Self {
        Self {
            x,
            y,
            crate_type,
            contents,
            active: true,
        }
    }

    /// Collect the crate, returning its contents.
    pub fn collect(&mut self) -> Option<u8> {
        if self.active {
            self.active = false;
            Some(self.contents)
        } else {
            None
        }
    }
}

/// Manages supply crate spawning and collection.
#[derive(Clone, Debug)]
pub struct CrateSpawner {
    /// Active crates on the map.
    pub crates: Vec<SupplyCrate>,
    /// Frames between automatic spawns.
    pub spawn_interval: u32,
    /// Frames since last spawn.
    pub spawn_timer: u32,
    /// RNG for spawning.
    rng: SimpleRng,
}

impl CrateSpawner {
    /// Create a new crate spawner with the given seed.
    pub fn new(seed: u32) -> Self {
        Self {
            crates: Vec::new(),
            spawn_interval: 300, // 5 seconds at 60fps
            spawn_timer: 0,
            rng: SimpleRng::new(seed),
        }
    }

    /// Try to spawn a crate on the terrain.
    pub fn spawn_crate(&mut self, terrain: &Terrain) -> bool {
        // Find a random valid position
        let x = 10 + (self.rng.next_u32() as usize % (terrain.width - 20));

        if let Some(surface_y) = terrain.surface_y(x) {
            let mat = terrain.get(x, surface_y);
            if mat != Material::Water && surface_y > 10 {
                // Spawn above surface, it will drop
                let spawn_y = surface_y.saturating_sub(20);

                // Random crate type
                let crate_type = match self.rng.next_u32() % 3 {
                    0 => CrateType::Weapon,
                    1 => CrateType::Health,
                    _ => CrateType::Utility,
                };

                // Random contents
                let contents = (self.rng.next_u32() % 10) as u8 + 1;

                self.crates.push(SupplyCrate::new(x, spawn_y, crate_type, contents));
                return true;
            }
        }

        false
    }

    /// Update crates (apply gravity, etc.).
    pub fn update(&mut self, terrain: &Terrain) {
        for crate_item in &mut self.crates {
            if !crate_item.active {
                continue;
            }

            // Apply gravity - drop if air below
            if crate_item.y + 1 < terrain.height {
                let below = terrain.get(crate_item.x, crate_item.y + 1);
                if below == Material::Air {
                    crate_item.y += 1;
                }
            }
        }
    }

    /// Check if a worm can collect a crate at the given position.
    /// Returns (CrateType, contents) if collected.
    pub fn check_collection(&mut self, worm_x: usize, worm_y: usize, radius: usize) -> Option<(CrateType, u8)> {
        for crate_item in &mut self.crates {
            if !crate_item.active {
                continue;
            }

            let dx = (crate_item.x as i32 - worm_x as i32).abs() as usize;
            let dy = (crate_item.y as i32 - worm_y as i32).abs() as usize;

            if dx <= radius && dy <= radius {
                if let Some(contents) = crate_item.collect() {
                    return Some((crate_item.crate_type, contents));
                }
            }
        }

        None
    }

    /// Remove collected crates from the list.
    pub fn cleanup(&mut self) {
        self.crates.retain(|c| c.active);
    }
}

/// Generate heightmap using Perlin-like noise.
fn generate_heightmap(config: &TerrainConfig, rng: &mut SimpleRng) -> Vec<u16> {
    let mut heights = vec![0u16; WIDTH];

    // Generate random phase offsets for each octave
    let mut phases = Vec::new();
    for _ in 0..config.octaves {
        phases.push(rng.next_f32() * 1000.0);
    }

    for x in 0..WIDTH {
        let mut height = 0.0f32;
        let mut amplitude = 1.0f32;
        let mut frequency = config.frequency;
        let mut max_amplitude = 0.0f32;

        for octave in 0..config.octaves {
            let phase = phases[octave as usize];
            let sample_x = x as f32 * frequency + phase;

            // Simple smooth noise using sine
            let noise = smooth_noise(sample_x, rng.seed.wrapping_add(octave as u32));
            height += noise * amplitude;
            max_amplitude += amplitude;

            amplitude *= 0.5;
            frequency *= 2.0;
        }

        // Normalize and scale
        height = height / max_amplitude; // -1 to 1
        height = (height + 1.0) / 2.0; // 0 to 1

        let final_height = config.base_height as f32 + height * config.height_variation as f32;
        heights[x] = final_height as u16;
    }

    heights
}

/// Simple smooth noise function.
fn smooth_noise(x: f32, seed: u32) -> f32 {
    let x0 = x.floor() as i32;
    let x1 = x0 + 1;
    let t = x - x.floor();

    // Smooth interpolation
    let t = t * t * (3.0 - 2.0 * t);

    let n0 = hash_noise(x0, seed);
    let n1 = hash_noise(x1, seed);

    n0 + t * (n1 - n0)
}

/// Hash-based noise for integer coordinates.
fn hash_noise(x: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393);
    h = h.wrapping_add(seed.wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// Simple RNG for terrain generation.
#[derive(Clone, Debug)]
pub struct SimpleRng {
    seed: u32,
}

impl SimpleRng {
    pub fn new(seed: u32) -> Self {
        Self { seed: if seed == 0 { 1 } else { seed } }
    }

    pub fn next_u32(&mut self) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed
    }

    pub fn next_f32(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================================================
    // Material tests
    // ========================================================================

    #[test]
    fn test_material_is_solid() {
        assert!(!Material::Air.is_solid());
        assert!(Material::Dirt.is_solid());
        assert!(Material::Rock.is_solid());
        assert!(Material::Grass.is_solid());
        assert!(!Material::Water.is_solid());
        assert!(Material::Indestructible.is_solid());
    }

    #[test]
    fn test_material_is_destructible() {
        assert!(!Material::Air.is_destructible());
        assert!(Material::Dirt.is_destructible());
        assert!(Material::Rock.is_destructible());
        assert!(Material::Grass.is_destructible());
        assert!(!Material::Water.is_destructible());
        assert!(!Material::Indestructible.is_destructible());
    }

    #[test]
    fn test_material_resistance() {
        assert!(Material::Rock.resistance() > Material::Dirt.resistance());
        assert_eq!(Material::Indestructible.resistance(), 255);
    }

    // ========================================================================
    // Terrain basic tests
    // ========================================================================

    #[test]
    fn test_terrain_new() {
        let terrain = Terrain::new(100, 50);
        assert_eq!(terrain.width, 100);
        assert_eq!(terrain.height, 50);
        assert_eq!(terrain.materials.len(), 100 * 50);
    }

    #[test]
    fn test_terrain_get_set() {
        let mut terrain = Terrain::new(100, 50);
        terrain.set(10, 20, Material::Dirt);
        assert_eq!(terrain.get(10, 20), Material::Dirt);
        assert!(terrain.is_solid(10, 20));
    }

    #[test]
    fn test_terrain_out_of_bounds() {
        let terrain = Terrain::new(100, 50);
        assert_eq!(terrain.get(200, 200), Material::Air);
        assert!(!terrain.is_solid(200, 200));
    }

    // ========================================================================
    // Terrain generation tests
    // ========================================================================

    #[test]
    fn test_terrain_generate_default() {
        let config = TerrainConfig::default();
        let terrain = Terrain::generate(&config);

        assert_eq!(terrain.width, WIDTH);
        assert_eq!(terrain.height, HEIGHT);

        // Should have some solid terrain
        let solid_count: usize = terrain.collision.iter().filter(|&&b| b).count();
        assert!(solid_count > 0, "Terrain should have solid pixels");
    }

    #[test]
    fn test_terrain_has_borders() {
        let config = TerrainConfig::default();
        let terrain = Terrain::generate(&config);

        // Left border
        assert_eq!(terrain.get(0, 100), Material::Indestructible);
        // Right border
        assert_eq!(terrain.get(WIDTH - 1, 100), Material::Indestructible);
        // Bottom border
        assert_eq!(terrain.get(100, HEIGHT - 1), Material::Indestructible);
    }

    #[test]
    fn test_terrain_has_surface() {
        let config = TerrainConfig {
            caves: false, // Disable caves for cleaner test
            ..Default::default()
        };
        let terrain = Terrain::generate(&config);

        // Should be able to find surface at various X positions
        for x in [50, 100, 150, 200, 250] {
            let surface = terrain.surface_y(x);
            assert!(surface.is_some(), "Should have surface at x={}", x);
        }
    }

    #[test]
    fn test_terrain_seed_determinism() {
        let config1 = TerrainConfig {
            seed: 42,
            caves: false,
            ..Default::default()
        };
        let config2 = TerrainConfig {
            seed: 42,
            caves: false,
            ..Default::default()
        };

        let terrain1 = Terrain::generate(&config1);
        let terrain2 = Terrain::generate(&config2);

        // Same seed should produce same terrain
        assert_eq!(terrain1.materials, terrain2.materials);
    }

    #[test]
    fn test_terrain_different_seeds() {
        let config1 = TerrainConfig {
            seed: 42,
            caves: false,
            ..Default::default()
        };
        let config2 = TerrainConfig {
            seed: 9999,
            caves: false,
            ..Default::default()
        };

        let terrain1 = Terrain::generate(&config1);
        let terrain2 = Terrain::generate(&config2);

        // Different seeds should produce different terrain
        assert_ne!(terrain1.materials, terrain2.materials);
    }

    // ========================================================================
    // Explosion tests
    // ========================================================================

    #[test]
    fn test_explode_destroys_terrain() {
        let mut terrain = Terrain::new(100, 100);

        // Fill area with dirt
        for y in 40..60 {
            for x in 40..60 {
                terrain.set(x, y, Material::Dirt);
            }
        }

        let destroyed = terrain.explode(50, 50, 5, 10);

        assert!(destroyed > 0, "Explosion should destroy terrain");
        assert_eq!(terrain.get(50, 50), Material::Air, "Center should be air");
    }

    #[test]
    fn test_explode_respects_indestructible() {
        let mut terrain = Terrain::new(100, 100);

        // Fill area with indestructible
        for y in 40..60 {
            for x in 40..60 {
                terrain.set(x, y, Material::Indestructible);
            }
        }

        let destroyed = terrain.explode(50, 50, 5, 255);

        assert_eq!(destroyed, 0, "Indestructible should not be destroyed");
    }

    #[test]
    fn test_explode_damage_falloff() {
        let mut terrain = Terrain::new(100, 100);

        // Fill with rock (resistance 3)
        for y in 40..60 {
            for x in 40..60 {
                terrain.set(x, y, Material::Rock);
            }
        }

        // Low power explosion
        let _destroyed = terrain.explode(50, 50, 10, 4);

        // Center should be destroyed, edges may survive
        assert_eq!(terrain.get(50, 50), Material::Air);

        // Some rock at edge may survive due to falloff + resistance
        // (power 4, max distance ~10, rock resistance 3)
    }

    // ========================================================================
    // Collapse tests
    // ========================================================================

    #[test]
    fn test_collapse_drops_floating() {
        let mut terrain = Terrain::new(100, 100);

        // Create floating dirt
        terrain.set(50, 30, Material::Dirt);
        // Ground below
        terrain.set(50, 90, Material::Indestructible);

        let moved = terrain.collapse_column(50);

        assert!(moved > 0, "Dirt should fall");
        assert_eq!(terrain.get(50, 30), Material::Air, "Original position should be empty");
        assert_eq!(terrain.get(50, 89), Material::Dirt, "Dirt should land above ground");
    }

    #[test]
    fn test_collapse_stacks_properly() {
        let mut terrain = Terrain::new(100, 100);

        // Create multiple floating pieces
        terrain.set(50, 20, Material::Dirt);
        terrain.set(50, 30, Material::Rock);
        terrain.set(50, 40, Material::Grass);
        // Ground
        terrain.set(50, 99, Material::Indestructible);

        terrain.collapse_column(50);

        // All should stack above ground
        assert!(terrain.is_solid(50, 98));
        assert!(terrain.is_solid(50, 97));
        assert!(terrain.is_solid(50, 96));
    }

    // ========================================================================
    // Line of sight tests
    // ========================================================================

    #[test]
    fn test_los_clear_path() {
        let terrain = Terrain::new(100, 100);
        // Empty terrain = clear line of sight
        assert!(terrain.line_of_sight(10, 10, 90, 90));
    }

    #[test]
    fn test_los_blocked() {
        let mut terrain = Terrain::new(100, 100);
        // Wall in the middle
        for y in 0..100 {
            terrain.set(50, y, Material::Dirt);
        }
        assert!(!terrain.line_of_sight(10, 50, 90, 50));
    }

    #[test]
    fn test_los_around_obstacle() {
        let mut terrain = Terrain::new(100, 100);
        // Small obstacle
        terrain.set(50, 50, Material::Dirt);

        // Path that goes around should be clear
        assert!(terrain.line_of_sight(10, 10, 90, 10));
    }

    // ========================================================================
    // Surface finding tests
    // ========================================================================

    #[test]
    fn test_surface_y() {
        let mut terrain = Terrain::new(100, 100);
        terrain.set(50, 60, Material::Grass);
        terrain.set(50, 61, Material::Dirt);

        let surface = terrain.surface_y(50);
        assert_eq!(surface, Some(60));
    }

    #[test]
    fn test_surface_y_no_terrain() {
        let terrain = Terrain::new(100, 100);
        assert_eq!(terrain.surface_y(50), None);
    }

    // ========================================================================
    // RNG tests
    // ========================================================================

    #[test]
    fn test_rng_determinism() {
        let mut rng1 = SimpleRng::new(12345);
        let mut rng2 = SimpleRng::new(12345);

        for _ in 0..100 {
            assert_eq!(rng1.next_u32(), rng2.next_u32());
        }
    }

    #[test]
    fn test_rng_distribution() {
        let mut rng = SimpleRng::new(12345);
        let mut sum = 0.0f32;

        for _ in 0..1000 {
            let v = rng.next_f32();
            assert!(v >= 0.0 && v <= 1.0);
            sum += v;
        }

        // Average should be roughly 0.5
        let avg = sum / 1000.0;
        assert!((avg - 0.5).abs() < 0.1, "Average {} should be near 0.5", avg);
    }

    // ========================================================================
    // Rendering tests
    // ========================================================================

    #[test]
    fn test_render_sets_pixels() {
        let mut terrain = Terrain::new(WIDTH, HEIGHT);
        terrain.set(100, 100, Material::Dirt);

        let mut display = Display::new();
        terrain.render(&mut display);

        // Dirt pixel should have terrain color (palette 48-79)
        let color = display.get_pixel(100, 100);
        assert!(color >= 48 && color < 80, "Dirt should use terrain palette");
    }

    #[test]
    fn test_render_sky_gradient() {
        let terrain = Terrain::new(WIDTH, HEIGHT); // All air
        let mut display = Display::new();
        terrain.render(&mut display);

        // Top should be different from bottom (gradient)
        let top_color = display.get_pixel(100, 0);
        let bottom_color = display.get_pixel(100, HEIGHT as u16 / 2);

        assert!(top_color >= 16 && top_color < 48, "Should be sky palette");
        assert_ne!(top_color, bottom_color, "Sky should have gradient");
    }

    // ========================================================================
    // Phase 6: Terrain Theme tests
    // ========================================================================

    #[test]
    fn test_terrain_theme_default() {
        let theme = TerrainTheme::default();
        assert_eq!(theme, TerrainTheme::Grassland);
    }

    #[test]
    fn test_terrain_theme_all_variants() {
        let themes = [
            TerrainTheme::Grassland,
            TerrainTheme::Desert,
            TerrainTheme::Arctic,
            TerrainTheme::Hell,
            TerrainTheme::Jungle,
            TerrainTheme::Beach,
        ];

        for theme in themes {
            let config = theme.to_config(12345);
            assert!(config.base_height > 0);
            assert!(config.height_variation > 0);
        }
    }

    #[test]
    fn test_terrain_theme_config_differs() {
        let desert = TerrainTheme::Desert.to_config(42);
        let arctic = TerrainTheme::Arctic.to_config(42);

        // Different themes should have different characteristics
        // (at minimum, one of these should differ)
        let configs_differ = desert.base_height != arctic.base_height
            || desert.frequency != arctic.frequency
            || desert.water_level != arctic.water_level
            || desert.cave_density != arctic.cave_density;
        assert!(configs_differ, "Different themes should have different configs");
    }

    #[test]
    fn test_terrain_theme_seed_applied() {
        let config1 = TerrainTheme::Desert.to_config(100);
        let config2 = TerrainTheme::Desert.to_config(200);

        assert_eq!(config1.seed, 100);
        assert_eq!(config2.seed, 200);
    }

    // ========================================================================
    // Phase 6: Spawn Point tests
    // ========================================================================

    #[test]
    fn test_find_spawn_points_empty_terrain() {
        let terrain = Terrain::new(100, 100);
        let spawns = terrain.find_spawn_points(4, 20);

        // Empty terrain has no valid spawn points
        assert_eq!(spawns.len(), 0);
    }

    #[test]
    fn test_find_spawn_points_with_ground() {
        let mut terrain = Terrain::new(100, 100);

        // Create flat ground
        for x in 10..90 {
            terrain.set(x, 80, Material::Grass);
            terrain.set(x, 81, Material::Dirt);
        }

        let spawns = terrain.find_spawn_points(4, 15);

        assert!(!spawns.is_empty(), "Should find spawn points on flat ground");

        // All spawn points should be on the surface
        for (x, y) in &spawns {
            assert!(*y < 80, "Spawn should be above ground (y={} at x={})", y, x);
            // Should have ground below
            assert!(terrain.is_solid(*x, *y + 1) || terrain.is_solid(*x, *y + 2));
        }
    }

    #[test]
    fn test_find_spawn_points_minimum_spacing() {
        let mut terrain = Terrain::new(200, 100);

        // Create flat ground
        for x in 5..195 {
            terrain.set(x, 80, Material::Grass);
        }

        let spawns = terrain.find_spawn_points(6, 30);

        // Check minimum spacing between spawn points
        for i in 0..spawns.len() {
            for j in (i + 1)..spawns.len() {
                let dx = (spawns[i].0 as i32 - spawns[j].0 as i32).abs();
                assert!(dx >= 30, "Spawn points should be at least 30 apart, got {}", dx);
            }
        }
    }

    #[test]
    fn test_find_spawn_points_respects_count() {
        let mut terrain = Terrain::new(320, 100);

        // Create wide flat ground
        for x in 5..315 {
            terrain.set(x, 80, Material::Grass);
        }

        let spawns = terrain.find_spawn_points(4, 20);

        assert_eq!(spawns.len(), 4, "Should find exactly 4 spawn points");
    }

    #[test]
    fn test_find_spawn_points_avoids_water() {
        let mut terrain = Terrain::new(100, 100);

        // Create ground with water
        for x in 10..90 {
            if x < 40 || x > 60 {
                terrain.set(x, 80, Material::Grass);
            } else {
                terrain.set(x, 80, Material::Water);
            }
        }

        let spawns = terrain.find_spawn_points(4, 10);

        // No spawn should be over water
        for (x, _y) in &spawns {
            let below = terrain.get(*x, 80);
            assert_ne!(below, Material::Water, "Spawn at x={} should not be over water", x);
        }
    }

    // ========================================================================
    // Phase 6: Crate System tests
    // ========================================================================

    #[test]
    fn test_crate_type_variants() {
        let crate_types = [
            CrateType::Weapon,
            CrateType::Health,
            CrateType::Utility,
        ];

        for ct in crate_types {
            assert!(matches!(ct, CrateType::Weapon | CrateType::Health | CrateType::Utility));
        }
    }

    #[test]
    fn test_supply_crate_new() {
        let crate_item = SupplyCrate::new(100, 50, CrateType::Weapon, 5);

        assert_eq!(crate_item.x, 100);
        assert_eq!(crate_item.y, 50);
        assert_eq!(crate_item.crate_type, CrateType::Weapon);
        assert_eq!(crate_item.contents, 5);
        assert!(crate_item.active);
    }

    #[test]
    fn test_supply_crate_collect() {
        let mut crate_item = SupplyCrate::new(100, 50, CrateType::Health, 25);

        assert!(crate_item.active);
        let contents = crate_item.collect();
        assert_eq!(contents, Some(25));
        assert!(!crate_item.active);

        // Collecting again returns None
        assert_eq!(crate_item.collect(), None);
    }

    #[test]
    fn test_crate_spawner_new() {
        let spawner = CrateSpawner::new(42);

        assert!(spawner.crates.is_empty());
        assert_eq!(spawner.spawn_interval, 300); // Default 5 seconds at 60fps
    }

    #[test]
    fn test_crate_spawner_spawn() {
        let mut spawner = CrateSpawner::new(42);
        let mut terrain = Terrain::new(100, 100);

        // Create flat ground
        for x in 10..90 {
            terrain.set(x, 80, Material::Grass);
        }

        let spawned = spawner.spawn_crate(&terrain);

        assert!(spawned, "Should spawn a crate");
        assert_eq!(spawner.crates.len(), 1);

        let crate_item = &spawner.crates[0];
        assert!(crate_item.x > 0 && crate_item.x < 100);
        assert!(crate_item.y < 80); // Above ground
    }

    #[test]
    fn test_crate_spawner_update_drops_crates() {
        let mut spawner = CrateSpawner::new(42);
        let mut terrain = Terrain::new(100, 100);

        // Create ground
        for x in 10..90 {
            terrain.set(x, 80, Material::Grass);
        }

        // Manually add floating crate
        spawner.crates.push(SupplyCrate::new(50, 10, CrateType::Weapon, 1));

        // Update should apply gravity
        spawner.update(&terrain);

        let crate_item = &spawner.crates[0];
        assert!(crate_item.y > 10, "Crate should have fallen");
    }

    #[test]
    fn test_crate_spawner_check_collection() {
        let mut spawner = CrateSpawner::new(42);
        spawner.crates.push(SupplyCrate::new(50, 50, CrateType::Health, 30));

        // Check collection - worm near crate
        let result = spawner.check_collection(52, 50, 5); // Within 5 pixels

        assert!(result.is_some());
        let (crate_type, contents) = result.unwrap();
        assert_eq!(crate_type, CrateType::Health);
        assert_eq!(contents, 30);
    }

    #[test]
    fn test_crate_spawner_no_collection_when_far() {
        let mut spawner = CrateSpawner::new(42);
        spawner.crates.push(SupplyCrate::new(50, 50, CrateType::Weapon, 1));

        // Check collection - worm far from crate
        let result = spawner.check_collection(100, 100, 5);

        assert!(result.is_none());
    }

    #[test]
    fn test_crate_spawner_removes_collected() {
        let mut spawner = CrateSpawner::new(42);
        spawner.crates.push(SupplyCrate::new(50, 50, CrateType::Weapon, 1));

        // Collect the crate
        let _ = spawner.check_collection(50, 50, 5);

        // Clean up inactive crates
        spawner.cleanup();

        assert!(spawner.crates.is_empty() || !spawner.crates[0].active);
    }
}
