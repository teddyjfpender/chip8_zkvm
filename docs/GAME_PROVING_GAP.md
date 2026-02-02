# Game Logic Proving Gap Analysis

## Current State

The WORMS-8 prover has **infrastructure** but does **NOT** actually prove game logic.

### What IS Proven (with AIR constraints)

| Component | Columns | Constraints | What's Verified |
|-----------|---------|-------------|-----------------|
| CPU | 113 | ~70 | Instruction decoding, field parsing, some PC transitions |
| Memory | 9 | 4 | Read consistency via LogUp |
| Display | 7 | 1 | Multiplicity is boolean |
| Terrain | 9 | 1 | Multiplicity is boolean |

### What is NOT Proven

| Game Aspect | Status | Impact |
|-------------|--------|--------|
| **Physics** | ❌ Not constrained | Gravity, velocity, projectile motion unverified |
| **Damage** | ❌ Not constrained | Weapon damage calculations unverified |
| **Collisions** | ❌ Not constrained | Terrain/worm collisions unverified |
| **Turn Logic** | ❌ Not constrained | Turn progression, player switching unverified |
| **Win Conditions** | ❌ Not constrained | Team elimination, game over unverified |
| **Weapon Mechanics** | ❌ Not constrained | Ammo, firing, explosion radius unverified |
| **Instruction Semantics** | ❌ Mostly unconstrained | Only 3/113 instruction types have PC constraints |
| **Proof Verification** | ❌ Not constrained | Epoch proof verification opcodes traced but not proven |

## The Gap

### Current Flow (What Happens Now)

```
Game State Changes → Recorded in Trace → Committed to STARK
                                       ↓
                          BUT: No constraints verify
                               the game logic itself
```

The prover:
1. ✅ Records all game operations (memory, display, terrain)
2. ✅ Commits them to a Merkle tree
3. ✅ Generates a STARK proof of the commitment
4. ❌ Does NOT verify the operations follow game rules

### What "Proving Game Logic" Actually Means

To truly prove game logic, we need AIR constraints that verify:

```
∀ step: physics_update_correct(step) ∧
        damage_calculation_correct(step) ∧
        turn_transition_valid(step) ∧
        collision_detection_correct(step)
```

## Two Approaches to Fix This

### Approach 1: Run Game Through VM (Assembly-Level Proving)

Compile game logic to WORMS-8 assembly so it executes real opcodes.

**Pros:**
- Uses existing CPU constraints
- Game logic becomes instruction sequences
- Composable with existing prover

**Cons:**
- Need complete CPU instruction constraints (currently ~3% done)
- Game logic must fit in VM constraints
- Complex game state in registers/memory

**What's Needed:**
1. Complete CPU constraints for all 113 instruction types
2. Game logic compiler (Rust → WORMS-8 assembly)
3. State encoding scheme (worms, terrain, etc. in memory)

**Status:** CPU constraints ~3% complete, no compiler exists

### Approach 2: Custom Game AIR (Game-Specific Constraints)

Create constraint equations that directly verify game rules.

**Pros:**
- Most efficient for complex game logic
- Can verify high-level properties directly
- No compilation needed

**Cons:**
- Requires game-specific AIR development
- More complex to implement
- Harder to audit

**What's Needed:**
1. Game state columns in trace (worm positions, health, ammo, etc.)
2. Physics constraint equations
3. Damage calculation constraints
4. Turn/phase transition constraints
5. Win condition constraints

**Status:** Trace records operations, but no game-specific AIR constraints exist

## Epoch Proof Verification Gap

### Current Implementation

The VM has proof verification opcodes:
```rust
F080: VERIFY_COMMITMENT  // Compare 32-byte hash
F081: LOAD_EPOCH_CTX     // Load epoch metadata
F082: STORE_STATE_HASH   // Compute state hash
F083: COMPARE_STATE_HASH // Compare state hashes
F084: EPOCH_BOUNDARY     // Mark epoch transition
```

These are **recorded** in `ProofOp` but **NOT constrained**:

```rust
pub enum ProofOp {
    VerifyCommitment { commitment, expected, success },
    StateHash { hash, addr },
    EpochBoundary { from_epoch, to_epoch, turn },
}
```

### The Problem

```
VM executes F080 → Records ProofOp::VerifyCommitment → Committed to STARK
                                                     ↓
                               BUT: No AIR constraint verifies
                                    commitment == expected
```

The verifier checks chain linkage in **software**, not in the STARK:
- `verify_epoch_chain_linkage()` - Rust code, not constraints
- A malicious prover could forge chain linkage

### What's Needed for Recursive Proving

1. **Commitment verification constraints** in CPU AIR:
   ```
   is_verify_commitment × (commitment - expected) = 0
   ```

2. **State hash constraints**:
   ```
   is_store_state_hash × (computed_hash - stored_hash) = 0
   ```

3. **Epoch boundary constraints**:
   ```
   is_epoch_boundary × (to_epoch - from_epoch - 1) = 0
   ```

4. **Nested proof verification** (true recursion):
   - Verify previous epoch's STARK proof within current proof
   - Requires IVC/IOP composition

## Recommendation

For the WORMS-8 game, I recommend **Approach 2 (Custom Game AIR)** because:

1. Game physics/damage are complex calculations
2. Worm state (position, health, ammo) is naturally columnar
3. Turn-based structure maps well to constraint epochs
4. Can verify high-level invariants directly

### Phased Implementation

**Phase 1: Game State Columns**
- Add worm state columns (x, y, health, team, ammo)
- Add turn/phase columns
- Add weapon state columns

**Phase 2: Physics Constraints**
- Gravity constraint: `new_vy = vy + gravity` (when falling)
- Position update: `new_x = x + vx`, `new_y = y + vy`
- Terrain collision: `is_solid(x, y) → velocity_zeroed`

**Phase 3: Damage Constraints**
- Explosion radius check
- Distance-based damage falloff
- Health update constraint

**Phase 4: Turn Constraints**
- Turn number progression
- Active worm switching
- Phase transitions (Aim → Fire → Resolve)

**Phase 5: Proof Verification Constraints**
- Commitment hash verification
- State hash verification
- Epoch boundary enforcement

## Current vs. Target Architecture

### Current
```
┌─────────────┐     ┌─────────────┐
│  Game Logic │ ──→ │   Trace     │ ──→ STARK (proves commitment only)
│  (Rust)     │     │  (witness)  │
└─────────────┘     └─────────────┘
```

### Target (Approach 2)
```
┌─────────────┐     ┌─────────────┐     ┌──────────────────┐
│  Game Logic │ ──→ │   Trace     │ ──→ │  Game AIR        │ ──→ STARK
│  (Rust)     │     │  (witness)  │     │  (constraints)   │     (proves game)
└─────────────┘     └─────────────┘     └──────────────────┘
                                               │
                                        Verifies:
                                        - Physics correct
                                        - Damage correct
                                        - Turns valid
                                        - Winner correct
```

## Summary

| Aspect | Current | Needed |
|--------|---------|--------|
| Game execution | ✅ Works | ✅ Done |
| Trace recording | ✅ Complete | ✅ Done |
| Basic STARK | ✅ Works | ✅ Done |
| CPU constraints | ⚠️ ~3% | 100% or game AIR |
| Physics constraints | ❌ None | Full physics AIR |
| Damage constraints | ❌ None | Damage calculation AIR |
| Turn constraints | ❌ None | Turn progression AIR |
| Proof verification | ❌ None | Commitment verification AIR |
| Recursive proving | ❌ None | IVC composition |
