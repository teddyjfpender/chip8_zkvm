#!/usr/bin/env python3
"""
T8NKS ROM Patcher

Patches generated levels directly into the T8NKS ROM.

Usage:
    # Replace map 0 with a generated level
    python rom_patcher.py --rom t8nks.ch8 --map 0 --terrain hills --seed 12345

    # Replace multiple maps
    python rom_patcher.py --rom t8nks.ch8 --map 0-5 --terrain random

    # Preview without patching
    python rom_patcher.py --rom t8nks.ch8 --map 0 --preview --terrain mountains
"""

import argparse
import os
import shutil
from pathlib import Path
from typing import List, Tuple, Optional
from level_generator import (
    Level, LevelConfig, TerrainType, generate_level,
    DISPLAY_WIDTH, TERRAIN_HEIGHT, TILE_SIZE, TILES_X, TILES_Y
)

# ROM layout constants (discovered by analysis)
MAP_START_OFFSET = 0x1A65  # Offset of map0 in compiled ROM
MAP_SIZE = 772  # Bytes per map (4 positions + 768 terrain)
NUM_MAPS = 33  # Total number of maps in T8NKS


def read_map_from_rom(rom: bytes, map_index: int) -> Tuple[Tuple[int, int], Tuple[int, int], bytes]:
    """Read a map from ROM and return (left_tank, right_tank, terrain_bytes)."""
    offset = MAP_START_OFFSET + map_index * MAP_SIZE
    data = rom[offset:offset + MAP_SIZE]

    left_tank = (data[0], data[1])
    right_tank = (data[2], data[3])
    terrain = data[4:]

    return left_tank, right_tank, terrain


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
                # Pack 16 horizontal pixels into 2 bytes (big-endian)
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


def patch_rom(rom: bytes, map_index: int, level_data: bytes) -> bytes:
    """Patch a single map in the ROM."""
    if len(level_data) != MAP_SIZE:
        raise ValueError(f"Level data size mismatch: expected {MAP_SIZE}, got {len(level_data)}")

    offset = MAP_START_OFFSET + map_index * MAP_SIZE
    rom_array = bytearray(rom)
    rom_array[offset:offset + MAP_SIZE] = level_data
    return bytes(rom_array)


def parse_map_range(range_str: str) -> List[int]:
    """Parse a map range like '0', '0-5', or '0,2,4'."""
    maps = []
    for part in range_str.split(","):
        if "-" in part:
            start, end = part.split("-")
            maps.extend(range(int(start), int(end) + 1))
        else:
            maps.append(int(part))
    return [m for m in maps if 0 <= m < NUM_MAPS]


def main():
    parser = argparse.ArgumentParser(description="Patch T8NKS ROM with generated levels")
    parser.add_argument("--rom", type=str, required=True,
                        help="Path to T8NKS ROM file")
    parser.add_argument("--output", type=str, default=None,
                        help="Output ROM path (default: <input>_patched.ch8)")
    parser.add_argument("--map", type=str, default="0",
                        help="Map index or range to patch (e.g., '0', '0-5', '0,2,4')")
    parser.add_argument("--terrain", type=str, default="hills",
                        choices=[t.value for t in TerrainType],
                        help="Terrain type for generated levels")
    parser.add_argument("--seed", type=int, default=None,
                        help="Base random seed (each map gets seed+index)")
    parser.add_argument("--preview", action="store_true",
                        help="Preview levels without patching")
    parser.add_argument("--extract", action="store_true",
                        help="Extract existing maps to ASCII preview")
    parser.add_argument("--min-height", type=int, default=8,
                        help="Minimum ground height")
    parser.add_argument("--max-height", type=int, default=40,
                        help="Maximum ground height")
    parser.add_argument("--symmetrical", action="store_true",
                        help="Generate symmetrical terrain")
    parser.add_argument("--backup", action="store_true",
                        help="Create backup of original ROM")

    args = parser.parse_args()

    # Read ROM
    rom_path = Path(args.rom)
    if not rom_path.exists():
        print(f"Error: ROM file not found: {rom_path}")
        return 1

    rom = rom_path.read_bytes()
    print(f"Loaded ROM: {rom_path} ({len(rom)} bytes)")

    # Parse map indices
    map_indices = parse_map_range(args.map)
    print(f"Target maps: {map_indices}")

    if args.extract:
        # Extract and display existing maps
        for idx in map_indices:
            left_tank, right_tank, terrain_bytes = read_map_from_rom(rom, idx)
            print(f"\n=== Map {idx} ===")
            print(f"Left tank: {left_tank}")
            print(f"Right tank: {right_tank}")
            print(f"Terrain: {len(terrain_bytes)} bytes")
        return 0

    # Generate and patch levels
    config = LevelConfig(
        terrain_type=TerrainType(args.terrain),
        min_ground_height=args.min_height,
        max_ground_height=args.max_height,
        symmetrical=args.symmetrical,
    )

    import random
    base_seed = args.seed if args.seed is not None else random.randint(0, 1000000)

    patched_rom = bytearray(rom)

    for idx in map_indices:
        config.seed = base_seed + idx
        level = generate_level(config)

        print(f"\n=== Map {idx} (seed: {config.seed}, terrain: {args.terrain}) ===")
        print(f"Left tank: {level.left_tank}")
        print(f"Right tank: {level.right_tank}")

        if args.preview:
            print(level.to_ascii())
        else:
            level_data = level_to_rom_bytes(level)
            offset = MAP_START_OFFSET + idx * MAP_SIZE
            patched_rom[offset:offset + MAP_SIZE] = level_data
            print(f"Patched at offset 0x{offset:04X}")

    if not args.preview:
        # Write patched ROM
        output_path = Path(args.output) if args.output else rom_path.with_stem(rom_path.stem + "_patched")

        if args.backup and rom_path.exists():
            backup_path = rom_path.with_suffix(".ch8.bak")
            shutil.copy(rom_path, backup_path)
            print(f"\nBackup created: {backup_path}")

        output_path.write_bytes(patched_rom)
        print(f"\nPatched ROM written: {output_path}")
        print(f"Size: {len(patched_rom)} bytes")

        # Verify patch
        verify_rom = output_path.read_bytes()
        for idx in map_indices:
            offset = MAP_START_OFFSET + idx * MAP_SIZE
            print(f"Map {idx} header: {verify_rom[offset:offset+4].hex()}")

    return 0


if __name__ == "__main__":
    exit(main())
