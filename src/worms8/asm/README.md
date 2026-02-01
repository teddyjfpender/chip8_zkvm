# WORMS-8 Full VM Game Architecture

## Overview

This document describes the architecture for running WORMS-8 games entirely through the VM,
enabling full ZK proof generation of game execution.

## Design Goals

1. **Complete VM Execution**: All game logic runs as WORMS-8 bytecode
2. **Provable Computation**: Every instruction is traced and can be proven
3. **Epoch-Based Proving**: Game split into epochs for incremental proofs
4. **Deterministic Replay**: Same seed + inputs = same outcome

## Memory Map

```
Address Range      Size     Description
─────────────────────────────────────────────────────
0x0000-0x01FF      512B     System area (fonts, vectors)
0x0200-0x0FFF      3.5KB    Game ROM (bytecode)
0x1000-0x1FFF      4KB      Game state (worms, projectiles)
0x2000-0x2FFF      4KB      Input buffer (per-frame inputs)
0x3000-0x3FFF      4KB      Scratch memory
0x4000-0x7FFF      16KB     Terrain data (collision mask)
0x8000-0xFFFF      32KB     Extended RAM
0x10000-0x1F9FF    64KB     Display buffer (320×200×8bit)
0x1FA00-0x1FFFF    1.5KB    Sprite/palette data
```

## Game State Layout (0x1000-0x1FFF)

```
Offset   Size    Description
───────────────────────────────────
0x1000   2B      Game phase (0=Setup, 1=Aiming, 2=Firing, etc.)
0x1002   2B      Current team (0-3)
0x1004   2B      Current worm index
0x1006   2B      Turn timer (frames)
0x1008   2B      Turn number
0x100A   2B      Wind strength (signed)
0x100C   2B      Selected weapon
0x100E   2B      Fire power (0-100)
0x1010   2B      Winner (-1 if none)
0x1012   4B      RNG state

; Worm data (16 worms max, 32 bytes each = 512 bytes)
0x1100   512B    Worm array [16]
  +0     2B      X position (signed)
  +2     2B      Y position (signed)
  +4     2B      Velocity X (fixed-point)
  +6     2B      Velocity Y (fixed-point)
  +8     1B      Team
  +9     1B      Health (0-100)
  +10    1B      State (0=Idle, 1=Walking, etc.)
  +11    1B      Facing (0=Left, 1=Right)
  +12    1B      Aim angle (0-255)
  +13    3B      Reserved

; Projectile data (8 projectiles max, 24 bytes each = 192 bytes)
0x1300   192B    Projectile array [8]
  +0     2B      X position (fixed-point high)
  +2     2B      Y position (fixed-point high)
  +4     2B      Velocity X (fixed-point)
  +6     2B      Velocity Y (fixed-point)
  +8     2B      Fuse timer
  +10    1B      Weapon type
  +11    1B      Active flag
  +12    1B      Team
  +13    3B      Reserved

; Team ammo (4 teams × 16 weapons = 64 bytes)
0x1400   64B     Ammo array [4][16]
```

## Epoch-Based Proving

### Epoch Structure

```
┌─────────────┐     ┌─────────────┐     ┌─────────────┐
│  Epoch 0    │────▶│  Epoch 1    │────▶│  Epoch 2    │
│  (Setup +   │     │  (Turns     │     │  (Turns     │
│   Turn 0)   │     │   1-4)      │     │   5-8)      │
└─────────────┘     └─────────────┘     └─────────────┘
      │                   │                   │
      ▼                   ▼                   ▼
   Proof_0             Proof_1             Proof_2
   (Genesis)         (Verifies_0)        (Verifies_1)
```

### Epoch Data Structure

```rust
struct Epoch {
    epoch_id: u32,
    start_state_hash: [u8; 32],   // Hash of game state at epoch start
    end_state_hash: [u8; 32],     // Hash of game state at epoch end
    input_commitment: [u8; 32],   // Merkle root of inputs this epoch
    instruction_count: u64,       // VM instructions executed
    prev_proof_hash: [u8; 32],    // Hash of previous epoch's proof (0 for genesis)
}
```

### Proving Flow

1. **Epoch Start**: Commit to initial state hash
2. **Execution**: Run N turns (configurable, e.g., 4 turns per epoch)
3. **Epoch End**: Commit to final state hash + input merkle root
4. **Generate Proof**: Prove state transition is valid
5. **Next Epoch**: Verify previous proof hash, continue

### Cross-Epoch Verification

Each epoch's proof includes:
- `prev_proof_hash`: Must match the hash of the previous epoch's proof
- `start_state_hash`: Must match previous epoch's `end_state_hash`

This creates a proof chain where verifying the final proof implies all previous epochs were valid.

## Instruction Budget (per operation)

| Operation | Est. Instructions | Notes |
|-----------|-------------------|-------|
| Game frame (idle) | ~500 | Update physics, timers |
| Worm movement | ~200 | Per worm per frame |
| Projectile update | ~300 | Per projectile per frame |
| Explosion | ~2000 | Terrain modification + damage |
| Terrain collapse | ~1000 | Per column affected |
| Aiming UI | ~100 | Angle display update |

**Estimated per turn**: ~50,000-100,000 instructions
**Estimated per game**: 5M-20M instructions

## Assembler Syntax

```asm
; WORMS-8 Assembly

.org 0x200          ; Set origin

; Standard CHIP-8
    LD V0, 5        ; 6005
    LD V1, V0       ; 8010
    ADD V0, 10      ; 700A
    JP main         ; 1NNN

; Extended opcodes
    EXPLODE V0, V1, V2    ; F010 0120 (explode at VX,VY radius VZ)
    TSAMPLE V3, V4, V5    ; F012 3450 (sample terrain into V5)
    SIN V6                ; F034 0600 (ACC = sin(V6) * 256)
    MUL8 V7, V8           ; F032 0078 (ACC = V7 * V8)

; Labels and symbols
main:
    CALL update_physics
    CALL render_frame
    JP main

; Data
.data
worm_sprites: .byte 0xFF, 0x81, 0x81, 0xFF
```

## File Structure

```
src/worms8/asm/
├── README.md           # This document
├── mod.rs              # Module exports
├── assembler.rs        # WORMS-8 assembler
├── disassembler.rs     # For debugging
├── game/
│   ├── mod.rs
│   ├── main.w8s        # Game entry point
│   ├── terrain.w8s     # Terrain generation/manipulation
│   ├── physics.w8s     # Projectile physics
│   ├── worm.w8s        # Worm logic
│   ├── weapons.w8s     # Weapon firing
│   ├── render.w8s      # Display rendering
│   └── input.w8s       # Input handling
└── epoch.rs            # Epoch management for proving
```

## Implementation Phases

### Phase 1: Assembler (Current)
- [ ] Basic assembler with standard CHIP-8 opcodes
- [ ] Extended WORMS-8 opcode support
- [ ] Label resolution
- [ ] Include directives

### Phase 2: Core Game Loop
- [ ] Memory map initialization
- [ ] Main loop skeleton
- [ ] Input polling
- [ ] Frame timing

### Phase 3: Game Logic
- [ ] Terrain generation
- [ ] Worm movement
- [ ] Projectile physics
- [ ] Collision detection
- [ ] Damage calculation

### Phase 4: Epoch Integration
- [ ] State hashing
- [ ] Epoch boundaries
- [ ] Proof chain verification
- [ ] Incremental proving API

### Phase 5: Full Game
- [ ] All weapons
- [ ] Win conditions
- [ ] UI rendering
- [ ] Sound (optional)
