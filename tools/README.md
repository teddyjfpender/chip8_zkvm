# T8NKS Level Generation Tools

Procedural level generators for the T8NKS tank battle game. Create infinite unique levels and prove your gameplay with zero-knowledge proofs.

## Quick Start

```bash
# Generate a complete ROM with 33 procedural levels
python3 tools/generate_infinite_levels.py

# Play your generated levels
cargo run --features ui --release -- play roms/t8nks/t8nks_infinite.ch8 --xochip

# Play AND generate a ZK proof of your gameplay
cargo run --features "ui,stwo" --release -- play roms/t8nks/t8nks_infinite.ch8 --xochip --prove
```

## Requirements

- Python 3.7+
- No external Python dependencies (uses only stdlib)
- Original T8NKS ROM at `roms/t8nks/t8nks.ch8`

## Scripts

### `generate_infinite_levels.py`

The easiest way to create a custom T8NKS ROM with procedural terrain.

```bash
# Generate with random seed
python3 tools/generate_infinite_levels.py

# Generate with specific seed (reproducible - share with friends!)
python3 tools/generate_infinite_levels.py 12345
```

**Features:**
- Generates all 33 levels with varied terrain
- Terrain difficulty progresses through levels (flat → hills → mountains → canyon)
- Some levels have symmetrical terrain for fair battles
- Tanks are placed on automatically-flattened platforms
- Output saved to `roms/t8nks/t8nks_infinite.ch8` and `roms/t8nks/t8nks_infinite_<seed>.ch8`

**Level Progression:**
| Levels | Terrain Types | Difficulty |
|--------|---------------|------------|
| 0-2    | Flat, Hills   | Easy       |
| 3-5    | Mountains, Canyon, Fortress | Medium |
| 6-9    | Mountains, Canyon, Symmetrical | Hard |
| 10+    | Cycles with increasing variety | Expert |

### `level_generator.py`

Low-level terrain generator for creating individual levels with fine-grained control.

```bash
# Preview a hills level with ASCII art
python3 tools/level_generator.py --terrain hills --seed 42 --preview

# Generate multiple levels as Octo source code
python3 tools/level_generator.py --terrain mountains --count 5 --output levels.8o

# Generate with specific height parameters
python3 tools/level_generator.py \
    --terrain canyon \
    --min-height 5 \
    --max-height 45 \
    --symmetrical \
    --preview
```

**Terrain Types:**

| Type | Description |
|------|-------------|
| `flat` | Gentle, mostly flat terrain with minor variations |
| `hills` | Rolling hills using Perlin noise (default) |
| `mountains` | Sharp peaks and deep valleys |
| `canyon` | Deep V-shaped valley in the center |
| `fortress` | Stepped, plateau-style terrain |
| `islands` | Terrain with gaps (advanced) |
| `random` | Randomly picks from above types |

**Options:**
- `--seed N` - Random seed for reproducibility
- `--min-height N` - Minimum terrain height in pixels (default: 8)
- `--max-height N` - Maximum terrain height in pixels (default: 40)
- `--symmetrical` - Mirror terrain horizontally
- `--preview` - Show ASCII art preview
- `--format octo|binary|ascii` - Output format

### `rom_patcher.py`

Patch individual maps in an existing T8NKS ROM for surgical edits.

```bash
# Replace map 0 with a canyon level
python3 tools/rom_patcher.py \
    --rom roms/t8nks/t8nks.ch8 \
    --map 0 \
    --terrain canyon \
    --seed 777

# Replace maps 0-10 with random terrain
python3 tools/rom_patcher.py \
    --rom roms/t8nks/t8nks.ch8 \
    --map 0-10 \
    --terrain random \
    --output roms/t8nks/t8nks_custom.ch8

# Preview without patching
python3 tools/rom_patcher.py \
    --rom roms/t8nks/t8nks.ch8 \
    --map 0 \
    --terrain mountains \
    --preview

# Extract info about existing maps
python3 tools/rom_patcher.py \
    --rom roms/t8nks/t8nks.ch8 \
    --map 0-5 \
    --extract
```

## How It Works

### Terrain Generation

1. **Height Map**: 1D Perlin noise generates terrain heights for each X coordinate
2. **Bitmap Conversion**: Heights are converted to a 128×48 pixel bitmap
3. **Tank Placement**: Algorithm finds flat areas in left/right zones
4. **Platform Flattening**: Terrain under each tank is flattened for perfect placement

### Tank Placement Algorithm

```
1. Scan zone for candidate positions (left: x=8-45, right: x=85-120)
2. Score each position by:
   - Flatness (height variation under tank width)
   - Height preference (moderate heights preferred)
3. Select randomly from top 40% of candidates
4. Flatten terrain under tank to create stable platform
```

### Level Data Format

Each T8NKS level is 772 bytes stored in column-major order:

```
┌─────────────────────────────────────────────────────────────┐
│ Bytes 0-1: Left tank position (x, y) in screen coordinates  │
│ Bytes 2-3: Right tank position (x, y) in screen coordinates │
│ Bytes 4-771: Terrain bitmap (768 bytes)                     │
│   - 128×48 pixels (top 16 rows reserved for UI)             │
│   - Stored as 8 columns × 3 rows of 16×16 pixel tiles       │
│   - Column-major order: col0-row0, col0-row1, col0-row2,    │
│                         col1-row0, col1-row1, col1-row2...  │
│   - Each tile = 32 bytes (16 rows × 2 bytes per row)        │
└─────────────────────────────────────────────────────────────┘
```

## ASCII Preview

The level generator outputs ASCII previews with tank positions marked:

```
Left tank: (17, 28)
Right tank: (102, 34)
────────────────────────────────────────────────────────────────
        LLLL
        LLLL
        LLLL
        LLLL
        █████                                    RRRR
        ███████                            ████  RRRR
       ██████████  ███                    ██████ RRRR
      █████████████████                  ████████RRRR█
████████████████████████████████████████████████████████████████
```

- `L` marks the left (player) tank position
- `R` marks the right (NPC) tank position
- `█` shows terrain

## ZK Proving Integration

Generate cryptographic proofs of your T8NKS gameplay:

```bash
# Generate a tournament ROM with a specific seed
python3 tools/generate_infinite_levels.py 2024

# Play and prove your gameplay
cargo run --features "ui,stwo" --release -- \
    play roms/t8nks/t8nks_infinite_2024.ch8 \
    --xochip \
    --prove \
    --proof my_gameplay.bin

# Anyone can verify your proof without the full trace
# The proof cryptographically attests to:
# - Which ROM was executed (Blake2s hash)
# - How many instructions were run
# - Final game state (registers, PC)
```

**Tournament Use Case:**
1. Organizer generates ROM with public seed: `python3 tools/generate_infinite_levels.py 2024`
2. Players compete on identical procedural levels
3. Players submit ZK proofs of their high scores
4. Proofs verify gameplay was valid without revealing strategy

## Examples

### Create a Challenging ROM

```bash
# Generate with extreme terrain
python3 tools/rom_patcher.py \
    --rom roms/t8nks/t8nks.ch8 \
    --map 0-32 \
    --terrain mountains \
    --min-height 5 \
    --max-height 45 \
    --output roms/t8nks/t8nks_extreme.ch8
```

### Preview Before Committing

```bash
# See what level 0 would look like as a canyon
python3 tools/level_generator.py --terrain canyon --seed 100 --preview
```

### Batch Generate for Testing

```bash
# Generate 10 different ROMs
for seed in {1..10}; do
    python3 tools/generate_infinite_levels.py $seed
    mv roms/t8nks/t8nks_infinite.ch8 "roms/t8nks/batch_$seed.ch8"
done
```
