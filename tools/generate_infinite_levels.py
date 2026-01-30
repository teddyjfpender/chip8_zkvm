#!/usr/bin/env python3
"""
T8NKS Infinite Levels Generator

Generates a complete T8NKS ROM with procedurally generated levels.
Each run creates unique terrain based on the seed.

Usage:
    python generate_infinite_levels.py [seed]

Examples:
    # Generate with random seed
    python generate_infinite_levels.py

    # Generate with specific seed (reproducible)
    python generate_infinite_levels.py 12345

    # The generated ROM can be played:
    cargo run --features ui --release -- play roms/t8nks/t8nks_infinite.ch8 --xochip
"""

import sys
import random
from pathlib import Path
from datetime import datetime

# Import from our level generator
from level_generator import (
    Level, LevelConfig, TerrainType, generate_level,
    DISPLAY_WIDTH, TERRAIN_HEIGHT, TILE_SIZE, TILES_X, TILES_Y
)

# ROM constants
MAP_START_OFFSET = 0x1A65
MAP_SIZE = 772
NUM_MAPS = 33

# Different terrain themes for variety
TERRAIN_PROGRESSION = [
    # Early levels: gentler terrain
    (TerrainType.FLAT, {"min_height": 10, "max_height": 25}),
    (TerrainType.HILLS, {"min_height": 8, "max_height": 30}),
    (TerrainType.HILLS, {"min_height": 10, "max_height": 35}),

    # Mid levels: more variety
    (TerrainType.MOUNTAINS, {"min_height": 5, "max_height": 35}),
    (TerrainType.CANYON, {"min_height": 8, "max_height": 40}),
    (TerrainType.FORTRESS, {"min_height": 10, "max_height": 35}),

    # Later levels: challenging terrain
    (TerrainType.MOUNTAINS, {"min_height": 5, "max_height": 42}),
    (TerrainType.CANYON, {"min_height": 5, "max_height": 45}),
    (TerrainType.HILLS, {"min_height": 5, "max_height": 40, "symmetrical": True}),

    # Boss levels: extreme terrain
    (TerrainType.FORTRESS, {"min_height": 8, "max_height": 44, "symmetrical": True}),
]


def level_to_rom_bytes(level: Level) -> bytes:
    """Convert a Level to ROM-compatible bytes."""
    data = bytearray()

    # Tank positions
    data.append(level.left_tank[0])
    data.append(level.left_tank[1])
    data.append(level.right_tank[0])
    data.append(level.right_tank[1])

    # Terrain bitmap in COLUMN-MAJOR order (how the game reads it)
    # Order: column 0 (3 tiles), column 1 (3 tiles), ... column 7 (3 tiles)
    for tile_col in range(TILES_X):  # 8 columns
        for tile_row in range(TILES_Y):  # 3 rows per column
            for y in range(TILE_SIZE):  # 16 pixel rows per tile
                pixel_y = tile_row * TILE_SIZE + y
                byte1 = 0
                byte2 = 0
                for x in range(8):
                    pixel_x = tile_col * TILE_SIZE + x
                    if pixel_y < len(level.terrain) and pixel_x < len(level.terrain[0]):
                        if level.terrain[pixel_y][pixel_x]:
                            byte1 |= (1 << (7 - x))
                for x in range(8):
                    pixel_x = tile_col * TILE_SIZE + 8 + x
                    if pixel_y < len(level.terrain) and pixel_x < len(level.terrain[0]):
                        if level.terrain[pixel_y][pixel_x]:
                            byte2 |= (1 << (7 - x))
                data.append(byte1)
                data.append(byte2)

    return bytes(data)


def generate_level_config(level_index: int, base_seed: int) -> LevelConfig:
    """Generate appropriate config for a level based on progression."""
    # Cycle through terrain types with increasing difficulty
    theme_index = level_index % len(TERRAIN_PROGRESSION)
    terrain_type, params = TERRAIN_PROGRESSION[theme_index]

    config = LevelConfig(
        terrain_type=terrain_type,
        seed=base_seed + level_index,
        min_ground_height=params.get("min_height", 8),
        max_ground_height=params.get("max_height", 40),
        symmetrical=params.get("symmetrical", False),
    )

    return config


def main():
    # Parse seed from command line or generate random
    if len(sys.argv) > 1:
        try:
            base_seed = int(sys.argv[1])
        except ValueError:
            print(f"Invalid seed: {sys.argv[1]}")
            return 1
    else:
        base_seed = random.randint(0, 999999)

    print(f"╔════════════════════════════════════════════════════╗")
    print(f"║      T8NKS INFINITE LEVELS GENERATOR               ║")
    print(f"╠════════════════════════════════════════════════════╣")
    print(f"║  Seed: {base_seed:<44} ║")
    print(f"║  Levels: {NUM_MAPS:<42} ║")
    print(f"╚════════════════════════════════════════════════════╝")
    print()

    # Find the original ROM
    script_dir = Path(__file__).parent
    project_root = script_dir.parent
    original_rom_path = project_root / "roms" / "t8nks" / "t8nks.ch8"

    if not original_rom_path.exists():
        print(f"Error: Original ROM not found at {original_rom_path}")
        return 1

    # Load original ROM
    rom = bytearray(original_rom_path.read_bytes())
    print(f"Loaded: {original_rom_path}")
    print(f"ROM size: {len(rom)} bytes")
    print()

    # Generate and patch all levels
    print("Generating levels...")
    print("─" * 50)

    for i in range(NUM_MAPS):
        config = generate_level_config(i, base_seed)
        level = generate_level(config)

        # Patch into ROM
        level_data = level_to_rom_bytes(level)
        offset = MAP_START_OFFSET + i * MAP_SIZE
        rom[offset:offset + MAP_SIZE] = level_data

        # Show progress
        terrain_name = config.terrain_type.value.ljust(10)
        sym = "S" if config.symmetrical else " "
        print(f"  Level {i:2d}: {terrain_name} [{sym}] "
              f"tanks: ({level.left_tank[0]:3d},{level.left_tank[1]:2d}) "
              f"({level.right_tank[0]:3d},{level.right_tank[1]:2d})")

    print("─" * 50)
    print()

    # Save patched ROM
    output_path = project_root / "roms" / "t8nks" / f"t8nks_infinite_{base_seed}.ch8"
    output_path.write_bytes(rom)

    print(f"✓ Generated ROM: {output_path}")
    print(f"  Size: {len(rom)} bytes")
    print()
    print("To play:")
    print(f"  cargo run --features ui --release -- play {output_path} --xochip")
    print()
    print("To prove your gameplay:")
    print(f"  cargo run --features \"ui,stwo\" --release -- play {output_path} --xochip --prove")
    print()

    # Also create a symlink/copy as t8nks_infinite.ch8 for convenience
    latest_path = project_root / "roms" / "t8nks" / "t8nks_infinite.ch8"
    latest_path.write_bytes(rom)
    print(f"Also saved as: {latest_path}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
