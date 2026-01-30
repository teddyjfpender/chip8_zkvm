# Worms Total Wormage Implementation Plan

A comprehensive plan to implement a Worms-style artillery game with high-fidelity graphics and zero-knowledge proof generation using STWO.

## Vision

Recreate the essential Worms (1995) experience:
- Destructible pixel-based terrain
- Turn-based artillery combat
- Multiple weapons with physics
- 256-color VGA-style graphics
- Provable gameplay for tournaments

```
┌────────────────────────────────────────────────────────────────────────┐
│  WORMS ZK - Turn 3                              Wind: ←←← 15           │
│  Player 1: ████████░░ 80HP                                             │
├────────────────────────────────────────────────────────────────────────┤
│                                                                        │
│                    ░░░                                                 │
│                   ░███░              ▄▄▄                               │
│                  ░█████░            █████                              │
│      ●          ░███████░          ███████                    ●        │
│     /█\        ░█████████░        █████████                  /█\       │
│  ▄▄█████▄▄▄▄▄░███████████░▄▄▄▄▄███████████▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄█████▄▄    │
│  ████████████████████████████████████████████████████████████████████  │
│  ████████████████████████████████████████████████████████████████████  │
│▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓│
│░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░WATER░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░│
└────────────────────────────────────────────────────────────────────────┘
```

---

## Part 1: VM Specification - "WORMS-8"

### 1.1 Display System

```
┌─────────────────────────────────────────────────────────┐
│  DISPLAY SPECIFICATION                                  │
├─────────────────────────────────────────────────────────┤
│  Resolution:     320 × 200 pixels                       │
│  Color Depth:    8-bit indexed (256 colors)             │
│  Palette:        256 entries × 3 bytes (RGB)            │
│  VRAM Size:      64,000 bytes (320 × 200)               │
│  Refresh:        60 Hz (simulated)                      │
└─────────────────────────────────────────────────────────┘
```

**Palette Organization:**
```
Index 0-15:    System colors (UI, text)
Index 16-47:   Sky gradient (32 shades)
Index 48-111:  Terrain palette (64 colors - earth, rock, grass)
Index 112-143: Water palette (32 shades, animated)
Index 144-175: Explosion palette (32 shades)
Index 176-223: Sprite palette (48 colors)
Index 224-255: Reserved/effects (32 colors)
```

**Memory-Mapped Display:**
```
0x10000 - 0x1F9FF: VRAM (64,000 bytes)
0x1FA00 - 0x1FCFF: Palette (768 bytes = 256 × 3)
0x1FD00 - 0x1FDFF: Display registers
```

### 1.2 Memory Map

```
┌──────────────────────────────────────────────────────────────┐
│  ADDRESS        SIZE      DESCRIPTION                        │
├──────────────────────────────────────────────────────────────┤
│  0x00000        512       System/Font ROM                    │
│  0x00200        32KB      Game ROM                           │
│  0x08200        32KB      RAM (variables, stack, terrain)    │
│  0x10000        64KB      VRAM (320×200 pixels)              │
│  0x1FA00        768       Palette RAM                        │
│  0x1FD00        256       I/O Registers                      │
└──────────────────────────────────────────────────────────────┘
Total: 128KB addressable
```

### 1.3 CPU Registers

```
V0-VF:     16 × 8-bit general purpose (CHIP-8 compatible)
I:         16-bit index register
PC:        16-bit program counter
SP:        8-bit stack pointer

Extended registers:
X0-X3:     4 × 16-bit extended registers (coordinates, physics)
ACC:       16-bit accumulator (for 16-bit math)
FLAGS:     8-bit flags (Zero, Carry, Negative, Overflow)
```

### 1.4 Instruction Set

**CHIP-8 Compatible Base** (0x0000 - 0x0FFF opcodes)
- All standard CHIP-8 instructions preserved
- XO-CHIP extensions included

**Extended Instructions** (0xF000+ range):

```
┌─────────────────────────────────────────────────────────────────────────┐
│  OPCODE      MNEMONIC           DESCRIPTION                             │
├─────────────────────────────────────────────────────────────────────────┤
│  DISPLAY OPERATIONS                                                     │
├─────────────────────────────────────────────────────────────────────────┤
│  F000 00E0   CLS256             Clear 320×200 display                   │
│  F001 NNNN   SETPAL I, NN       Set palette entry NN from [I]           │
│  F002 XYNN   PSET X, Y, C       Set pixel at (VX,VY) to color NN        │
│  F003 XYNN   PGET X, Y          Get pixel at (VX,VY) into VN            │
│  F004 XYNN   LINE X1,Y1,X2,Y2   Draw line from (VX,VY) to (VN,VM)       │
│  F005 XYNN   CIRCLE X, Y, R     Draw circle at (VX,VY) radius VN        │
│  F006 XYNN   FILL X, Y, C       Flood fill from (VX,VY) with color VN   │
│  F007 XYWH   BLIT I, X, Y, W, H Blit WxH sprite from [I] to (VX,VY)     │
│  F008 XYNN   RECT X, Y, W, H    Fill rectangle                          │
├─────────────────────────────────────────────────────────────────────────┤
│  TERRAIN OPERATIONS                                                     │
├─────────────────────────────────────────────────────────────────────────┤
│  F010 XYNN   EXPLODE X, Y, R    Create circular explosion at (VX,VY)    │
│  F011 XYNN   COLLAPSE           Apply gravity to terrain column VX      │
│  F012 XYNN   TSAMPLE X, Y       Sample terrain at (VX,VY) → VN (solid?) │
│  F013 XYNN   TLINE X1,Y1,X2,Y2  Terrain line-of-sight check             │
├─────────────────────────────────────────────────────────────────────────┤
│  PHYSICS OPERATIONS                                                     │
├─────────────────────────────────────────────────────────────────────────┤
│  F020 XYNN   SETVEL VX, VY      Set velocity (X0,X1) from (VX,VY)       │
│  F021 XYNN   ADDVEL VX, VY      Add to velocity (gravity, wind)         │
│  F022 XYNN   STEP               Apply velocity, return collision in VF  │
│  F023 XYNN   BOUNCE N           Bounce with elasticity N/256            │
├─────────────────────────────────────────────────────────────────────────┤
│  16-BIT MATH                                                            │
├─────────────────────────────────────────────────────────────────────────┤
│  F030 XYNN   ADD16 Xn, VX, VY   Xn = VX:VY + Xn (16-bit add)            │
│  F031 XYNN   SUB16 Xn, VX, VY   Xn = Xn - VX:VY (16-bit sub)            │
│  F032 XYNN   MUL8 VX, VY        ACC = VX × VY (8×8 → 16)                │
│  F033 XYNN   DIV16 VX           ACC = ACC / VX, VF = remainder          │
│  F034 XYNN   SIN VX             ACC = sin(VX) × 256 (lookup table)      │
│  F035 XYNN   COS VX             ACC = cos(VX) × 256 (lookup table)      │
├─────────────────────────────────────────────────────────────────────────┤
│  SOUND                                                                  │
├─────────────────────────────────────────────────────────────────────────┤
│  F040 XYNN   PLAY I, N          Play sample from [I], length N          │
│  F041 XYNN   TONE F, D          Play tone frequency F, duration D       │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## Part 2: Game Architecture

### 2.1 Game State Machine

```
┌─────────────────────────────────────────────────────────────────┐
│                         GAME STATES                             │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   ┌──────────┐     ┌──────────┐     ┌──────────┐               │
│   │  TITLE   │────▶│  SETUP   │────▶│  PLAY    │               │
│   └──────────┘     └──────────┘     └────┬─────┘               │
│        ▲                                 │                      │
│        │           ┌──────────┐          │                      │
│        └───────────│  RESULT  │◀─────────┘                      │
│                    └──────────┘                                 │
│                                                                 │
│   PLAY substates:                                               │
│   ┌─────────┐    ┌─────────┐    ┌─────────┐    ┌─────────┐    │
│   │  AIM    │───▶│  FIRE   │───▶│ RESOLVE │───▶│  NEXT   │    │
│   └─────────┘    └─────────┘    └─────────┘    └────┬────┘    │
│       ▲                                             │          │
│       └─────────────────────────────────────────────┘          │
└─────────────────────────────────────────────────────────────────┘
```

### 2.2 Terrain System

**Terrain Representation:**
```rust
struct Terrain {
    // Pixel data (collision mask)
    pixels: [[bool; 320]; 200],     // True = solid

    // Color data (for rendering)
    colors: [[u8; 320]; 200],       // Palette index

    // Terrain type (for effects)
    material: [[Material; 320]; 200],
}

enum Material {
    Air = 0,
    Dirt = 1,      // Standard destructible
    Rock = 2,      // Harder to destroy
    Grass = 3,     // Surface layer
    Water = 4,     // Drowns worms
    Indestructible = 5,
}
```

**Terrain Generation Algorithm:**
```
1. Generate base heightmap using Perlin noise
2. Add caves using cellular automata
3. Apply erosion simulation
4. Place indestructible bedrock at edges
5. Add grass layer on surface
6. Add water at bottom
7. Generate color gradients based on depth
```

**Destruction Physics:**
```
EXPLODE(x, y, radius, power):
    for each pixel in circle(x, y, radius):
        distance = dist(pixel, center)
        if distance < radius:
            damage = power × (1 - distance/radius)²
            if terrain[pixel].health < damage:
                terrain[pixel] = Air
                create_debris_particle(pixel)

    COLLAPSE_TERRAIN()  // Apply gravity to floating chunks

COLLAPSE_TERRAIN():
    for each column x:
        for y from bottom to top:
            if terrain[x,y] == Air and terrain[x,y-1] != Air:
                // Drop the terrain above
                drop_column_segment(x, y)
```

### 2.3 Physics Engine

**Projectile Physics:**
```
struct Projectile {
    x: f32,           // Position (sub-pixel precision)
    y: f32,
    vx: f32,          // Velocity
    vy: f32,
    gravity: f32,     // Affected by gravity?
    wind_factor: f32, // Affected by wind?
    bounce: f32,      // Elasticity (0-1)
    fuse: u16,        // Frames until detonation
    payload: Weapon,
}

UPDATE_PROJECTILE(p):
    // Apply forces
    p.vy += GRAVITY × p.gravity
    p.vx += wind × p.wind_factor

    // Move
    new_x = p.x + p.vx
    new_y = p.y + p.vy

    // Collision detection (Bresenham line)
    for each pixel along (p.x,p.y) to (new_x,new_y):
        if terrain[pixel] == Solid:
            if p.bounce > 0:
                reflect_velocity(p, surface_normal)
                p.vx *= p.bounce
                p.vy *= p.bounce
            else:
                DETONATE(p)
            return

    p.x = new_x
    p.y = new_y
    p.fuse -= 1
    if p.fuse == 0:
        DETONATE(p)
```

**Worm Physics:**
```
struct Worm {
    x: i16, y: i16,       // Position
    facing: Direction,     // Left/Right
    state: WormState,
    health: u8,
    team: u8,
}

enum WormState {
    Idle,
    Walking,
    Jumping,
    Falling,
    Firing,
    Damaged,
    Drowning,
    Dead,
}

UPDATE_WORM(w):
    match w.state:
        Falling:
            w.y += 1
            if terrain[w.x, w.y + WORM_HEIGHT] == Solid:
                fall_damage = calculate_fall_damage(fall_distance)
                w.health -= fall_damage
                w.state = Idle
            elif w.y > WATER_LEVEL:
                w.state = Drowning

        Walking:
            target_x = w.x + (1 if w.facing == Right else -1)
            if can_walk_to(w, target_x):
                w.x = target_x
            elif can_climb_to(w, target_x):
                w.x = target_x
                w.y -= 1  // Step up
```

### 2.4 Weapons System

```
┌────────────────────────────────────────────────────────────────────────┐
│  WEAPON          DAMAGE   RADIUS   BEHAVIOR                           │
├────────────────────────────────────────────────────────────────────────┤
│  Bazooka         50       30       Straight shot, affected by wind    │
│  Grenade         50       35       Bounces, 3-second fuse             │
│  Cluster Bomb    25×5     20       Splits into 5 bomblets             │
│  Dynamite        75       45       Placed, 5-second fuse              │
│  Shotgun         25×2     10       Two shots, instant hit-scan        │
│  Uzi             10×10    5        Rapid fire, pushback               │
│  Air Strike      30×5     25       5 missiles from above              │
│  Holy Hand       100      60       Massive explosion                  │
│  Banana Bomb     75×5     30       Bounces, splits on detonation      │
│  Teleport        0        0        Instant repositioning              │
│  Ninja Rope      0        0        Swing and release                  │
│  Blowtorch       5/tick   3        Dig through terrain                │
│  Pneumatic Drill 5/tick   2        Dig downward                       │
└────────────────────────────────────────────────────────────────────────┘
```

---

## Part 3: Proving Architecture

### 3.1 Trace Format Changes

The trace must capture all game state for proving:

```rust
struct WormsTraceRow {
    // CPU State
    step: u64,
    pc: u16,
    opcode: u16,
    registers: [u8; 16],
    extended_regs: [u16; 4],
    accumulator: u16,

    // Memory Operations
    mem_ops: Vec<MemOp>,

    // Display Operations (NEW)
    display_ops: Vec<DisplayOp>,

    // Terrain Operations (NEW)
    terrain_ops: Vec<TerrainOp>,

    // Physics State (NEW)
    physics_ops: Vec<PhysicsOp>,

    // RNG
    rng_state: u32,
    rng_output: Option<u8>,

    // Input
    input_state: InputState,
}

enum DisplayOp {
    SetPixel { x: u16, y: u16, color: u8 },
    Blit { x: u16, y: u16, w: u8, h: u8, data_hash: [u8; 32] },
    SetPalette { index: u8, r: u8, g: u8, b: u8 },
    Clear,
}

enum TerrainOp {
    Destroy { x: u16, y: u16 },
    Create { x: u16, y: u16, material: u8 },
    Collapse { column: u16, from_y: u16, to_y: u16 },
}

enum PhysicsOp {
    ProjectileMove { id: u8, from: (i16,i16), to: (i16,i16) },
    Collision { id: u8, x: i16, y: i16 },
    Explosion { x: i16, y: i16, radius: u8, damage: u8 },
    Damage { worm_id: u8, amount: u8 },
}
```

### 3.2 Proving Components

```
┌─────────────────────────────────────────────────────────────────────────┐
│                        PROVING COMPONENTS                               │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐                │
│  │    CPU      │    │   Memory    │    │   Display   │                │
│  │  Component  │    │  Component  │    │  Component  │                │
│  │             │    │             │    │             │                │
│  │ - Fetch     │    │ - Read/Write│    │ - Pixel ops │                │
│  │ - Decode    │    │ - ROM verify│    │ - Palette   │                │
│  │ - Execute   │    │ - Consistency    │ - Blit      │                │
│  │ - Registers │    │             │    │             │                │
│  └──────┬──────┘    └──────┬──────┘    └──────┬──────┘                │
│         │                  │                  │                        │
│         └────────────┬─────┴─────────────────┘                        │
│                      │                                                 │
│                      ▼                                                 │
│              ┌───────────────┐                                         │
│              │    LogUp      │                                         │
│              │  Permutation  │                                         │
│              └───────────────┘                                         │
│                                                                         │
│  NEW COMPONENTS:                                                        │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐                │
│  │  Terrain    │    │   Physics   │    │    RNG      │                │
│  │  Component  │    │  Component  │    │  Component  │                │
│  │             │    │             │    │             │                │
│  │ - Destroy   │    │ - Gravity   │    │ - LFSR      │                │
│  │ - Collapse  │    │ - Collision │    │ - Seed      │                │
│  │ - Material  │    │ - Bounce    │    │ - Fairness  │                │
│  └─────────────┘    └─────────────┘    └─────────────┘                │
└─────────────────────────────────────────────────────────────────────────┘
```

### 3.3 Constraint System

**Display Constraints:**
```
// Pixel write consistency
for each SetPixel(x, y, color) operation:
    assert: 0 ≤ x < 320
    assert: 0 ≤ y < 200
    assert: 0 ≤ color < 256
    assert: VRAM[y * 320 + x]' = color  // New value matches

// Palette constraints
for each SetPalette(idx, r, g, b):
    assert: 0 ≤ idx < 256
    assert: 0 ≤ r, g, b < 256
```

**Terrain Constraints:**
```
// Explosion physics
for each Explosion(x, y, radius):
    for pixel in affected_area:
        if dist(pixel, center) < radius:
            assert: terrain[pixel]' = Air OR terrain[pixel] = Indestructible

// Collapse physics
for each Collapse(col, from, to):
    assert: terrain[col, from..to] was floating
    assert: terrain[col, new_y..new_y+(to-from)] = moved content
```

**Physics Constraints:**
```
// Projectile motion
for each ProjectileMove(from, to):
    assert: to.x = from.x + vx
    assert: to.y = from.y + vy + gravity
    assert: no solid terrain between from and to (or collision recorded)

// Damage calculation
for each Damage(worm, amount):
    assert: explosion occurred within damage radius
    assert: amount = base_damage × distance_falloff
```

### 3.4 Proving Optimizations

**Challenge**: 320×200 = 64,000 pixels per frame is expensive to prove.

**Solutions:**

1. **Dirty Rectangle Tracking**
   ```
   Only prove pixels that changed:
   - Track bounding box of modifications
   - Hash unchanged regions
   - Full proof only for dirty regions
   ```

2. **Hierarchical Commitments**
   ```
   ┌─────────────────────────────────────┐
   │  Frame Commitment (Merkle Root)     │
   ├───────────┬───────────┬─────────────┤
   │  Tile 0   │  Tile 1   │  Tile N     │  (32×32 tiles)
   ├─────┬─────┼─────┬─────┼─────┬───────┤
   │ Sub │ Sub │ Sub │ Sub │ ... │       │  (8×8 sub-tiles)
   └─────┴─────┴─────┴─────┴─────┴───────┘

   Only expand tiles that changed
   ```

3. **Terrain Delta Compression**
   ```
   Instead of proving full terrain state:
   - Commit to initial terrain hash
   - Prove each modification operation
   - Final state = initial + verified deltas
   ```

---

## Part 4: Implementation Phases

### Phase 1: VM Foundation (2 weeks)

**Week 1: Core VM**
```
□ Define memory map and register set
□ Implement basic fetch-decode-execute cycle
□ Add 320×200×8bit framebuffer
□ Implement palette system
□ Basic drawing primitives (PSET, LINE, RECT)
□ Frame rendering to window
```

**Week 2: Extended Instructions**
```
□ Implement BLIT for sprites
□ Implement CIRCLE and FILL
□ Add 16-bit math operations
□ Add sin/cos lookup tables
□ Basic sound system (optional)
□ Input handling (keyboard + mouse)
```

**Deliverable**: VM that can run simple graphics demos

### Phase 2: Terrain System (2 weeks)

**Week 3: Terrain Generation**
```
□ Implement Perlin noise generator
□ Create heightmap-based terrain
□ Add material types and colors
□ Implement depth-based coloring
□ Add caves using cellular automata
□ Water layer at bottom
```

**Week 4: Terrain Physics**
```
□ EXPLODE instruction (circular destruction)
□ COLLAPSE instruction (gravity on terrain)
□ Debris particle system
□ Terrain sampling for collision
□ Line-of-sight checks
```

**Deliverable**: Destructible terrain demo

### Phase 3: Game Mechanics (3 weeks)

**Week 5: Worm Entity**
```
□ Worm struct and rendering
□ Walking physics (climb small steps)
□ Falling and fall damage
□ Drowning in water
□ Health and death
□ Team colors
```

**Week 6: Weapons - Basic**
```
□ Projectile physics system
□ Bazooka (basic arcing shot)
□ Grenade (bouncing, timed)
□ Dynamite (placed explosive)
□ Explosion effects and damage
```

**Week 7: Weapons - Advanced**
```
□ Shotgun (hitscan)
□ Cluster bomb (splitting)
□ Air strike (multiple projectiles)
□ Ninja rope (swinging)
□ Teleport
□ Blowtorch/drill (terrain digging)
```

**Deliverable**: Playable single-player demo

### Phase 4: Game Flow (2 weeks)

**Week 8: Turn System**
```
□ Turn timer
□ Wind system (random per turn)
□ Camera following active worm/projectile
□ Turn transition animations
□ Sudden death mode
```

**Week 9: UI and Polish**
```
□ Health bars
□ Weapon selection UI
□ Power/angle indicator
□ Wind indicator
□ Team status display
□ Victory/defeat screens
```

**Deliverable**: Complete game loop

### Phase 5: Proving Integration (3 weeks)

**Week 10: Trace System**
```
□ Extended trace format for Worms-8
□ Display operation recording
□ Terrain operation recording
□ Physics operation recording
□ Trace serialization
```

**Week 11: Proving Components**
```
□ CPU component (adapted from CHIP-8)
□ Memory component (larger address space)
□ Display component (8-bit pixels)
□ Terrain component (destruction proofs)
□ Physics component (motion verification)
```

**Week 12: Integration and Testing**
```
□ Full proof generation pipeline
□ Verification
□ Performance optimization
□ Test with real gameplay
□ Proof size optimization
```

**Deliverable**: Provable Worms gameplay

### Phase 6: Procedural Content (1 week)

**Week 13: Level Generation**
```
□ Multiple terrain themes
□ Procedural worm placement
□ Weapon crate spawning
□ Seed-based reproducibility
□ Python tools for level generation
```

**Deliverable**: Infinite procedural levels

---

## Part 5: File Structure

```
chip8_stwo_vm/
├── src/
│   ├── lib.rs
│   ├── chip8/              # Existing CHIP-8 implementation
│   │
│   ├── worms8/             # NEW: Worms-8 VM
│   │   ├── mod.rs          # Module exports
│   │   ├── vm.rs           # Main VM struct and execution loop
│   │   ├── cpu.rs          # CPU registers and instruction decoding
│   │   ├── memory.rs       # Memory map implementation
│   │   ├── display.rs      # 320×200×8bit framebuffer
│   │   ├── palette.rs      # 256-color palette management
│   │   ├── opcodes.rs      # Instruction implementations
│   │   ├── terrain.rs      # Terrain system
│   │   ├── physics.rs      # Projectile and worm physics
│   │   ├── sound.rs        # Audio system (optional)
│   │   └── input.rs        # Keyboard/mouse input
│   │
│   ├── worms_game/         # NEW: Game logic (runs on Worms-8)
│   │   ├── mod.rs
│   │   ├── worm.rs         # Worm entity
│   │   ├── weapons.rs      # Weapon definitions
│   │   ├── turn.rs         # Turn management
│   │   ├── ui.rs           # UI rendering
│   │   └── levels.rs       # Level generation
│   │
│   ├── trace/
│   │   ├── mod.rs
│   │   ├── chip8.rs        # Existing CHIP-8 trace
│   │   └── worms8.rs       # NEW: Worms-8 trace format
│   │
│   ├── prover/
│   │   ├── components/
│   │   │   ├── chip8/      # Existing CHIP-8 components
│   │   │   └── worms8/     # NEW: Worms-8 components
│   │   │       ├── mod.rs
│   │   │       ├── cpu.rs
│   │   │       ├── memory.rs
│   │   │       ├── display.rs
│   │   │       ├── terrain.rs
│   │   │       └── physics.rs
│   │   └── ...
│   │
│   └── ui/
│       ├── chip8_window.rs
│       └── worms8_window.rs  # NEW: 320×200 window
│
├── tools/
│   ├── level_generator.py   # Existing T8NKS tool
│   ├── worms_level_gen.py   # NEW: Worms level generator
│   └── worms_sprite_ed.py   # NEW: Sprite editor (optional)
│
├── roms/
│   ├── t8nks/              # Existing
│   └── worms/              # NEW: Worms game ROM
│       ├── worms.w8        # Compiled game
│       ├── sprites/        # Sprite assets
│       └── levels/         # Pre-made levels
│
└── docs/
    ├── worms-implementation-plan.md  # This document
    └── worms8-spec.md                # VM specification
```

---

## Part 6: Technical Risks and Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Proving 64K display is too slow | High | Dirty rectangle tracking, hierarchical commits |
| Terrain physics too complex | Medium | Simplify collapse algorithm, limit explosion chain |
| Proof size too large | Medium | Delta compression, batch operations |
| Physics non-determinism | High | Fixed-point math, deterministic RNG |
| Memory constraints (128KB) | Low | Streaming terrain, compressed sprites |

---

## Part 7: Success Metrics

**MVP (Minimum Viable Product):**
- [ ] 320×200×256 color display working
- [ ] Destructible terrain with collapse
- [ ] 2 players, 2 worms each
- [ ] 3 weapons (bazooka, grenade, dynamite)
- [ ] Turn-based gameplay complete
- [ ] Proof generation < 60 seconds for 10-turn game

**Full Product:**
- [ ] All 12+ weapons implemented
- [ ] Ninja rope physics
- [ ] Procedural level generation
- [ ] Tournament mode with seed sharing
- [ ] Proof verification < 5 seconds
- [ ] Web-based proof viewer

---

## Part 8: Timeline Summary

```
┌──────────────────────────────────────────────────────────────────┐
│  WEEK   1   2   3   4   5   6   7   8   9   10  11  12  13      │
├──────────────────────────────────────────────────────────────────┤
│  VM     ████████                                                 │
│  Terrain        ████████                                         │
│  Game                   ████████████████                         │
│  Flow                                   ████████                 │
│  Proving                                        ████████████     │
│  Levels                                                     ████ │
├──────────────────────────────────────────────────────────────────┤
│  Total: ~13 weeks                                                │
└──────────────────────────────────────────────────────────────────┘
```

---

## Appendix A: Worms-8 Assembly Example

```asm
; Draw a worm sprite at position (V0, V1)
DRAW_WORM:
    ; Set index to worm sprite data
    LD I, WORM_SPRITE

    ; Blit 16×16 sprite
    F007 0110           ; BLIT I, V0, V1, 16, 16

    RET

; Fire bazooka with angle VA, power VB
FIRE_BAZOOKA:
    ; Calculate initial velocity
    LD V2, VA           ; Angle
    F034 20             ; SIN V2 → ACC
    F032 B0             ; MUL VB (power) × ACC
    ; ACC now has Y velocity component

    ; ... physics setup ...

    RET

; Explosion at (V0, V1) with radius V2
DO_EXPLOSION:
    F010 012            ; EXPLODE V0, V1, V2
    F011 00             ; COLLAPSE all affected columns

    ; Play sound
    LD I, SFX_BOOM
    F040 0020           ; PLAY I, 32 samples

    RET

WORM_SPRITE:
    ; 16×16 indexed color sprite data
    .db 0x00, 0x00, 0xB0, 0xB0, ...
```

---

## Appendix B: Palette Reference

```
Standard Worms Palette (subset):

SKY GRADIENT (16-47):
  16: #87CEEB (light sky blue)
  ...
  47: #1E90FF (darker blue at top)

TERRAIN - DIRT (48-79):
  48: #8B4513 (saddle brown - surface)
  ...
  79: #3D2314 (dark brown - deep)

TERRAIN - GRASS (80-95):
  80: #228B22 (forest green)
  ...
  95: #006400 (dark green)

WATER (112-127):
  112: #4169E1 (royal blue - surface)
  ...
  127: #000080 (navy - deep)

WORM COLORS (176-191):
  176-179: Team 1 (Pink)
  180-183: Team 2 (Blue)
  184-187: Team 3 (Green)
  188-191: Team 4 (Yellow)

EXPLOSION (144-159):
  144: #FFFF00 (yellow center)
  ...
  159: #8B0000 (dark red edge)
```

---

## Next Steps

1. **Review and approve this plan**
2. **Set up project structure** for Worms-8 module
3. **Begin Phase 1**: VM foundation with display system
4. **Create test harness** for incremental development

Ready to begin implementation upon approval.
