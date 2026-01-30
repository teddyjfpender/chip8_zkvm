#!/usr/bin/env python3
"""
T8NKS Level Generator

Generates procedural terrain for the T8NKS tank game.
Outputs Octo-format map data that can be inserted into t8nks.8o.

Usage:
    python level_generator.py [options]

Examples:
    # Generate a random level
    python level_generator.py --seed 12345

    # Generate a hilly level
    python level_generator.py --terrain hills --seed 42

    # Generate multiple levels
    python level_generator.py --count 5 --output levels.8o
"""

import argparse
import random
import math
from dataclasses import dataclass
from typing import List, Tuple, Optional
from enum import Enum


# Display constants (XO-CHIP hi-res mode)
DISPLAY_WIDTH = 128
DISPLAY_HEIGHT = 64
UI_HEIGHT = 16  # Top 16 pixels reserved for UI
TERRAIN_HEIGHT = DISPLAY_HEIGHT - UI_HEIGHT  # 48 pixels for terrain

# Map layout
TILE_SIZE = 16
TILES_X = DISPLAY_WIDTH // TILE_SIZE  # 8 columns
TILES_Y = TERRAIN_HEIGHT // TILE_SIZE  # 3 rows
BYTES_PER_TILE = TILE_SIZE * 2  # 16 rows × 2 bytes per row = 32 bytes

# Tank sprite size (for collision avoidance)
TANK_WIDTH = 8
TANK_HEIGHT = 4


class TerrainType(Enum):
    FLAT = "flat"
    HILLS = "hills"
    MOUNTAINS = "mountains"
    CANYON = "canyon"
    ISLANDS = "islands"
    FORTRESS = "fortress"
    RANDOM = "random"


@dataclass
class LevelConfig:
    """Configuration for level generation."""
    terrain_type: TerrainType = TerrainType.HILLS
    seed: Optional[int] = None
    min_ground_height: int = 8  # Minimum ground height in pixels
    max_ground_height: int = 40  # Maximum ground height
    roughness: float = 0.5  # 0.0 = smooth, 1.0 = jagged
    symmetrical: bool = False  # Mirror terrain horizontally
    player_side: str = "left"  # "left", "right", or "random"


@dataclass
class Level:
    """A generated level."""
    left_tank: Tuple[int, int]
    right_tank: Tuple[int, int]
    terrain: List[List[bool]]  # 128×48 bitmap (True = solid)

    def to_bytes(self) -> bytes:
        """Convert to raw bytes for ROM patching."""
        data = bytearray()

        # Tank positions
        data.append(self.left_tank[0])
        data.append(self.left_tank[1])
        data.append(self.right_tank[0])
        data.append(self.right_tank[1])

        # Terrain bitmap as 16×16 tiles in COLUMN-MAJOR order
        # The game draws: (0,16), (0,32), (0,48), then (16,16), (16,32), (16,48), etc.
        # So we output: column 0 (3 tiles), column 1 (3 tiles), ... column 7 (3 tiles)
        for tile_col in range(TILES_X):  # 8 horizontal columns
            for tile_row in range(TILES_Y):  # 3 vertical tiles per column
                for y in range(TILE_SIZE):  # 16 rows per tile
                    pixel_y = tile_row * TILE_SIZE + y
                    # Pack 16 horizontal pixels into 2 bytes
                    byte1 = 0
                    byte2 = 0
                    for x in range(8):
                        pixel_x = tile_col * TILE_SIZE + x
                        if pixel_y < len(self.terrain) and pixel_x < len(self.terrain[0]):
                            if self.terrain[pixel_y][pixel_x]:
                                byte1 |= (1 << (7 - x))
                    for x in range(8):
                        pixel_x = tile_col * TILE_SIZE + 8 + x
                        if pixel_y < len(self.terrain) and pixel_x < len(self.terrain[0]):
                            if self.terrain[pixel_y][pixel_x]:
                                byte2 |= (1 << (7 - x))
                    data.append(byte1)
                    data.append(byte2)

        return bytes(data)

    def to_octo(self, name: str = "generated") -> str:
        """Convert to Octo source format."""
        lines = [f": map_{name}"]

        # Tank positions
        lines.append(f"\t{self.left_tank[0]} {self.left_tank[1]}")
        lines.append(f"\t{self.right_tank[0]} {self.right_tank[1]}")

        # Terrain as hex bytes
        raw = self.to_bytes()[4:]  # Skip position bytes
        for i in range(0, len(raw), 8):
            chunk = raw[i:i+8]
            hex_str = " ".join(f"0x{b:02X}" for b in chunk)
            lines.append(f"\t{hex_str}")

        return "\n".join(lines)

    def to_ascii(self) -> str:
        """Render as ASCII art for preview with tank positions marked."""
        # Add header showing tank positions
        header = [
            f"Left tank: ({self.left_tank[0]}, {self.left_tank[1]})",
            f"Right tank: ({self.right_tank[0]}, {self.right_tank[1]})",
            "─" * (DISPLAY_WIDTH // 2),
        ]

        # Create the terrain grid (scaled down 2x horizontally)
        grid = []
        for y in range(TERRAIN_HEIGHT):
            row = []
            for x in range(0, DISPLAY_WIDTH, 2):
                # Show pixel if either of the 2 horizontal pixels is set
                if self.terrain[y][x] or self.terrain[y][x+1]:
                    row.append("█")
                else:
                    row.append(" ")
            grid.append(row)

        # Mark tank positions with 'L' and 'R' (convert screen Y to terrain Y)
        # Tank Y is in screen coordinates (0-63), terrain starts at Y=16
        left_terrain_y = self.left_tank[1] - UI_HEIGHT
        right_terrain_y = self.right_tank[1] - UI_HEIGHT
        left_x_scaled = self.left_tank[0] // 2
        right_x_scaled = self.right_tank[0] // 2

        # Draw tanks (8x4 pixels, scaled to 4x4 in preview)
        for dy in range(TANK_HEIGHT):
            for dx in range(TANK_WIDTH // 2):
                ly = left_terrain_y + dy
                lx = left_x_scaled + dx
                if 0 <= ly < TERRAIN_HEIGHT and 0 <= lx < len(grid[0]):
                    grid[ly][lx] = "L"

                ry = right_terrain_y + dy
                rx = right_x_scaled + dx
                if 0 <= ry < TERRAIN_HEIGHT and 0 <= rx < len(grid[0]):
                    grid[ry][rx] = "R"

        # Convert grid to string
        terrain_lines = ["".join(row) for row in grid]

        return "\n".join(header + terrain_lines)


def noise_1d(x: float, seed: int = 0) -> float:
    """Simple 1D noise function using sin."""
    random.seed(int(x * 1000) + seed)
    return random.random()


def interpolate(a: float, b: float, t: float) -> float:
    """Smooth interpolation."""
    t = t * t * (3 - 2 * t)  # Smoothstep
    return a + (b - a) * t


def perlin_1d(x: float, octaves: int = 4, persistence: float = 0.5, seed: int = 0) -> float:
    """1D Perlin-like noise for terrain generation."""
    total = 0.0
    frequency = 1.0
    amplitude = 1.0
    max_value = 0.0

    for i in range(octaves):
        # Get integer coordinates
        x0 = int(x * frequency)
        x1 = x0 + 1
        t = (x * frequency) - x0

        # Get noise values at integer points
        n0 = noise_1d(x0, seed + i * 1000)
        n1 = noise_1d(x1, seed + i * 1000)

        # Interpolate
        value = interpolate(n0, n1, t)
        total += value * amplitude
        max_value += amplitude

        frequency *= 2
        amplitude *= persistence

    return total / max_value


def generate_height_map(config: LevelConfig, rng: random.Random) -> List[int]:
    """Generate a 1D height map for terrain."""
    heights = []
    seed = config.seed or rng.randint(0, 1000000)

    if config.terrain_type == TerrainType.FLAT:
        # Flat terrain with minor variations
        base_height = (config.min_ground_height + config.max_ground_height) // 2
        for x in range(DISPLAY_WIDTH):
            noise = perlin_1d(x / 30, octaves=2, persistence=0.3, seed=seed)
            variation = int((noise - 0.5) * 4)
            heights.append(base_height + variation)

    elif config.terrain_type == TerrainType.HILLS:
        # Rolling hills
        for x in range(DISPLAY_WIDTH):
            noise = perlin_1d(x / 20, octaves=4, persistence=0.5, seed=seed)
            height = config.min_ground_height + int(noise * (config.max_ground_height - config.min_ground_height))
            heights.append(height)

    elif config.terrain_type == TerrainType.MOUNTAINS:
        # Sharp peaks
        for x in range(DISPLAY_WIDTH):
            noise = perlin_1d(x / 15, octaves=5, persistence=0.6, seed=seed)
            # Make peaks sharper
            noise = noise ** 0.7
            height = config.min_ground_height + int(noise * (config.max_ground_height - config.min_ground_height))
            heights.append(height)

    elif config.terrain_type == TerrainType.CANYON:
        # Deep valley in the middle
        for x in range(DISPLAY_WIDTH):
            # Base terrain
            noise = perlin_1d(x / 25, octaves=3, persistence=0.4, seed=seed)
            # Canyon shape (parabola)
            canyon_factor = abs(x - DISPLAY_WIDTH/2) / (DISPLAY_WIDTH/2)
            canyon_factor = canyon_factor ** 0.5  # Steep walls
            combined = noise * 0.3 + canyon_factor * 0.7
            height = config.min_ground_height + int(combined * (config.max_ground_height - config.min_ground_height))
            heights.append(height)

    elif config.terrain_type == TerrainType.ISLANDS:
        # Floating platforms
        for x in range(DISPLAY_WIDTH):
            noise = perlin_1d(x / 12, octaves=3, persistence=0.5, seed=seed)
            # Create gaps
            if noise < 0.3:
                heights.append(0)  # Gap
            else:
                height = config.min_ground_height + int((noise - 0.3) / 0.7 * (config.max_ground_height - config.min_ground_height))
                heights.append(height)

    elif config.terrain_type == TerrainType.FORTRESS:
        # Stepped terrain with plateaus
        for x in range(DISPLAY_WIDTH):
            noise = perlin_1d(x / 30, octaves=2, persistence=0.3, seed=seed)
            # Quantize to create steps
            steps = 5
            height = config.min_ground_height + int(noise * (config.max_ground_height - config.min_ground_height))
            step_size = (config.max_ground_height - config.min_ground_height) // steps
            height = (height // step_size) * step_size + config.min_ground_height
            heights.append(height)

    else:  # RANDOM - pick a random terrain type
        config.terrain_type = rng.choice([
            TerrainType.FLAT, TerrainType.HILLS, TerrainType.MOUNTAINS,
            TerrainType.CANYON, TerrainType.FORTRESS
        ])
        return generate_height_map(config, rng)

    # Apply symmetry if requested
    if config.symmetrical:
        for x in range(DISPLAY_WIDTH // 2):
            heights[DISPLAY_WIDTH - 1 - x] = heights[x]

    return heights


def heights_to_bitmap(heights: List[int]) -> List[List[bool]]:
    """Convert height map to 2D bitmap."""
    bitmap = [[False] * DISPLAY_WIDTH for _ in range(TERRAIN_HEIGHT)]

    for x, height in enumerate(heights):
        # Fill from bottom up
        for y in range(TERRAIN_HEIGHT - height, TERRAIN_HEIGHT):
            if 0 <= y < TERRAIN_HEIGHT:
                bitmap[y][x] = True

    return bitmap


def find_tank_position(heights: List[int], x_start: int, x_end: int, rng: random.Random) -> Tuple[int, int]:
    """Find a valid tank position on the terrain.

    Returns (x, y) where y is in screen coordinates (0 = top of display).
    The tank will be placed ON TOP of the terrain, not inside it.

    Scoring prefers:
    1. Flatter terrain (less height variation under tank)
    2. Higher terrain (so tank doesn't float in valleys)
    3. Reasonable height (not at extremes)
    """
    # Collect all candidate positions with their "quality" score
    candidates = []

    for x in range(x_start, min(x_end - TANK_WIDTH, DISPLAY_WIDTH - TANK_WIDTH)):
        # Get terrain heights under the entire tank width
        local_heights = heights[x:x + TANK_WIDTH]
        if not local_heights or len(local_heights) < TANK_WIDTH:
            continue

        # Calculate flatness (lower = flatter = better)
        flatness = max(local_heights) - min(local_heights)

        # Get the highest point under the tank (tank sits on top of this)
        max_height_under_tank = max(local_heights)

        # Skip positions where terrain is too high (tank would be off-screen or in UI)
        if max_height_under_tank > TERRAIN_HEIGHT - TANK_HEIGHT - 4:
            continue

        # Skip positions where terrain is too low (tank floating too much)
        if max_height_under_tank < 8:
            continue

        # Quality score (lower = better):
        # - Flatness is most important (weight 2)
        # - Prefer moderate heights (not too high, not too low)
        # - Ideal height is around 15-25 pixels
        ideal_height = 20
        height_penalty = abs(max_height_under_tank - ideal_height) * 0.3

        quality = flatness * 2 + height_penalty
        candidates.append((x, max_height_under_tank, quality))

    if not candidates:
        # Fallback: scan for any valid position
        for x in range(x_start, min(x_end, DISPLAY_WIDTH - TANK_WIDTH)):
            local_heights = heights[x:x + TANK_WIDTH]
            if local_heights:
                max_height = max(local_heights)
                if 5 <= max_height <= TERRAIN_HEIGHT - TANK_HEIGHT:
                    candidates.append((x, max_height, 0))

    if not candidates:
        # Ultimate fallback
        x = (x_start + x_end) // 2
        max_height = 15
        candidates = [(x, max_height, 0)]

    # Sort by quality and take the top candidates (best 40%)
    candidates.sort(key=lambda c: c[2])
    top_count = max(3, len(candidates) * 2 // 5)
    top_candidates = candidates[:top_count]

    # Randomly select from top candidates for variety
    chosen = rng.choice(top_candidates)
    tank_x = chosen[0]
    max_height_under_tank = chosen[1]

    # Calculate Y position: tank sits ON the terrain surface
    # Screen coordinates: y=0 is top, y=63 is bottom
    # Terrain starts at y=16 (after UI)
    # If terrain height is H pixels, the first solid terrain row is at:
    #   terrain_surface_y = UI_HEIGHT + (TERRAIN_HEIGHT - H)
    terrain_surface_y = UI_HEIGHT + (TERRAIN_HEIGHT - max_height_under_tank)

    # Tank should sit WITH its bottom touching the terrain surface
    # If tank height is 4 and we want bottom row to be at terrain_surface_y,
    # then tank top is at terrain_surface_y - TANK_HEIGHT + 1
    # (because tank occupies rows: top, top+1, top+2, top+3 = terrain_surface_y)
    tank_y = terrain_surface_y - TANK_HEIGHT + 1

    # Ensure tank is within valid screen bounds
    tank_y = max(UI_HEIGHT, min(tank_y, DISPLAY_HEIGHT - TANK_HEIGHT - 1))

    return (tank_x, tank_y)


def flatten_terrain_under_tank(terrain: List[List[bool]], tank_x: int, tank_y: int) -> None:
    """Flatten the terrain under a tank to create a stable platform.

    Modifies the terrain bitmap in-place to ensure the tank sits perfectly
    on a flat surface with no gaps or overlaps.
    """
    # Tank bottom row in screen coords
    tank_bottom_y = tank_y + TANK_HEIGHT - 1
    # Convert to terrain coords (terrain starts at UI_HEIGHT)
    tank_bottom_terrain_y = tank_bottom_y - UI_HEIGHT

    # The terrain surface should be at tank_bottom_terrain_y + 1
    # (tank sits ON TOP of terrain, so first solid row is one below tank bottom)
    target_surface_y = tank_bottom_terrain_y + 1

    # Flatten terrain under tank width (plus 1 pixel margin on each side for looks)
    margin = 1
    for x in range(max(0, tank_x - margin), min(DISPLAY_WIDTH, tank_x + TANK_WIDTH + margin)):
        # Clear everything above the target surface
        for y in range(0, target_surface_y):
            if 0 <= y < TERRAIN_HEIGHT:
                terrain[y][x] = False
        # Fill everything at and below the target surface
        for y in range(target_surface_y, TERRAIN_HEIGHT):
            if 0 <= y < TERRAIN_HEIGHT:
                terrain[y][x] = True


def generate_level(config: LevelConfig) -> Level:
    """Generate a complete level."""
    rng = random.Random(config.seed)

    # Generate terrain
    heights = generate_height_map(config, rng)
    terrain = heights_to_bitmap(heights)

    # Place tanks with clear separation
    # Left tank: x from 8 to 40 (left third)
    # Right tank: x from 85 to 115 (right third)
    # This ensures at least 45 pixels horizontal separation
    left_zone = (8, 45)
    right_zone = (85, 120)

    left_tank = find_tank_position(heights, *left_zone, rng)
    right_tank = find_tank_position(heights, *right_zone, rng)

    # Verify tanks are not at the same position (shouldn't happen with zones, but safety check)
    if abs(left_tank[0] - right_tank[0]) < 40:
        # Force separation
        right_tank = (max(right_tank[0], left_tank[0] + 50), right_tank[1])

    # Flatten terrain under each tank to ensure perfect placement
    flatten_terrain_under_tank(terrain, left_tank[0], left_tank[1])
    flatten_terrain_under_tank(terrain, right_tank[0], right_tank[1])

    return Level(left_tank, right_tank, terrain)


def main():
    parser = argparse.ArgumentParser(description="Generate T8NKS levels")
    parser.add_argument("--terrain", type=str, default="hills",
                        choices=[t.value for t in TerrainType],
                        help="Terrain type")
    parser.add_argument("--seed", type=int, default=None,
                        help="Random seed for reproducibility")
    parser.add_argument("--count", type=int, default=1,
                        help="Number of levels to generate")
    parser.add_argument("--output", type=str, default=None,
                        help="Output file (default: stdout)")
    parser.add_argument("--format", type=str, default="octo",
                        choices=["octo", "binary", "ascii"],
                        help="Output format")
    parser.add_argument("--preview", action="store_true",
                        help="Show ASCII preview")
    parser.add_argument("--min-height", type=int, default=8,
                        help="Minimum ground height")
    parser.add_argument("--max-height", type=int, default=40,
                        help="Maximum ground height")
    parser.add_argument("--symmetrical", action="store_true",
                        help="Generate symmetrical terrain")

    args = parser.parse_args()

    config = LevelConfig(
        terrain_type=TerrainType(args.terrain),
        seed=args.seed,
        min_ground_height=args.min_height,
        max_ground_height=args.max_height,
        symmetrical=args.symmetrical,
    )

    outputs = []

    for i in range(args.count):
        if args.seed is not None:
            config.seed = args.seed + i
        else:
            config.seed = random.randint(0, 1000000)

        level = generate_level(config)

        if args.preview or args.format == "ascii":
            print(f"\n=== Level {i+1} (seed: {config.seed}) ===")
            print(level.to_ascii())
            print()

        if args.format == "octo":
            outputs.append(level.to_octo(f"gen_{config.seed}"))
        elif args.format == "binary":
            outputs.append(level.to_bytes())

    # Write output
    if args.format == "binary":
        data = b"".join(outputs)
        if args.output:
            with open(args.output, "wb") as f:
                f.write(data)
            print(f"Wrote {len(data)} bytes to {args.output}")
        else:
            import sys
            sys.stdout.buffer.write(data)
    elif args.format == "octo" and not args.preview:
        text = "\n\n".join(outputs)
        if args.output:
            with open(args.output, "w") as f:
                f.write(text)
            print(f"Wrote {args.count} level(s) to {args.output}")
        else:
            print(text)


if __name__ == "__main__":
    main()
