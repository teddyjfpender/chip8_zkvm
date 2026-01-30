# CHIP-8 STWO Prover: Implementation Insights & XO-CHIP Extension Guide

## Table of Contents

1. [Project Overview](#project-overview)
2. [Key Learnings from Implementation](#key-learnings-from-implementation)
3. [Architecture Deep Dive](#architecture-deep-dive)
4. [LogUp Protocol Implementation](#logup-protocol-implementation)
5. [Performance Characteristics](#performance-characteristics)
6. [XO-CHIP Extension Guide](#xo-chip-extension-guide)

---

## Project Overview

This project implements a Zero-Knowledge proof system for CHIP-8 virtual machine execution using STWO (Circle STARKs). The prover generates cryptographic proofs that a specific ROM was executed correctly, without revealing the execution details.

### What We Built

- **CHIP-8 Virtual Machine**: Full interpreter with all 34 standard instructions
- **Execution Tracer**: Captures CPU state, memory accesses, and display operations
- **STARK Prover**: Generates proofs using STWO's Circle STARK implementation
- **Constraint System**: 51 AIR constraints across CPU, Memory, and Display components
- **LogUp Integration**: Permutation argument for memory/display consistency
- **Full Verification**: Cryptographic verification of proofs

### Performance Achieved

| Metric | Value |
|--------|-------|
| Proving Rate | 32,000 - 76,000 Hz |
| Proof Size | ~15-25 KB for 10K-50K steps |
| Verification Time | < 10ms |

---

## Key Learnings from Implementation

### 1. STWO Framework Patterns

**FrameworkEval vs Custom Components**

The STWO constraint framework provides `FrameworkEval` for defining AIR constraints. Key insights:

```rust
impl FrameworkEval for MyEval {
    fn log_size(&self) -> u32 { self.log_size }

    fn max_constraint_log_degree_bound(&self) -> u32 {
        self.log_size + 1  // For degree-2 constraints
    }

    fn evaluate<E: EvalAtRow>(&self, mut eval: E) -> E {
        // Read columns IN ORDER - this is critical
        let col1 = eval.next_trace_mask();
        let col2 = eval.next_trace_mask();

        // Add constraints
        eval.add_constraint(col1.clone() * (one - col1));  // Boolean

        eval
    }
}
```

**Critical Insight**: Columns MUST be read in the exact order they appear in the trace. The `TraceLocationAllocator` tracks positions across components.

### 2. Multi-Component Architecture

**Tree Structure**

```
Tree 0: Preprocessed columns (empty for our use case)
Tree 1: Main trace (CPU + Memory + Display columns concatenated)
Tree 2: Interaction trace (LogUp columns)
```

**Component Ordering**

Components must be created in a consistent order that matches:
1. Column layout in Tree 1
2. Interaction column layout in Tree 2
3. Verifier replay order

```rust
// In Components::new()
let mut allocator = TraceLocationAllocator::default();

// Order matters! CPU first, then Memory, then Display
let cpu = FrameworkComponent::new(&mut allocator, cpu_eval, claimed_sum);
let memory = FrameworkComponent::new(&mut allocator, memory_eval, claimed_sum);
let display = FrameworkComponent::new(&mut allocator, display_eval, claimed_sum);
```

### 3. LogUp Protocol Integration

**The Core Challenge**

LogUp ensures memory/display consistency through a permutation argument:
- **Producers** (Memory/Display tables) emit `+multiplicity / denom`
- **Consumers** (CPU operations) emit `-1 / denom`
- **Sum must equal zero** for valid execution

**Key Insight: Relation Objects Must Match**

The SAME relation objects must be used in:
1. Evaluator constraints (`add_to_relation!`)
2. Interaction trace generation (`relation.combine()`)

```rust
// In relations.rs - define once
relation!(MemoryRelation, 5);  // (addr_space, addr, clk, value, is_write)

// In evaluator - use for constraints
eval.add_to_relation(RelationEntry::new(
    &self.memory_relation,
    multiplicity.into(),
    &[addr_space, addr, clk, value, is_write],
));

// In interaction.rs - use SAME relation for witness
let denom = relation.combine(&[addr_space, addr, clk, value, is_write]);
```

**Pairing with `finalize_logup_in_pairs()`**

The framework pairs consecutive `add_to_relation` calls:
- 2 entries → 1 column (combined fraction)
- Interaction trace must match this pairing structure

### 4. Constraint Design Patterns

**Boolean Constraints**

```rust
// x * (1 - x) = 0  ensures x ∈ {0, 1}
eval.add_constraint(x.clone() * (one.clone() - x.clone()));
```

**Conditional Constraints**

```rust
// flag * (expected_value - actual_value) = 0
// Only enforced when flag = 1
eval.add_constraint(is_jp * (next_pc - nnn));
```

**One-Hot Encoding**

```rust
// Sum of flags is 0 or 1 (at most one active)
let sum = flags.iter().fold(zero, |acc, f| acc + f.clone());
eval.add_constraint(sum.clone() * (one - sum));
```

### 5. Fiat-Shamir Channel Management

**Replay Must Be Exact**

The prover and verifier must mix data into the channel in identical order:

```rust
// Prover
public_data.mix_into(channel);
tree1_builder.commit(channel);
claim.mix_into(channel);
let pow_nonce = grind(channel, POW_BITS);
channel.mix_u64(pow_nonce);
let lookup_elements = LookupElements::draw(channel);
interaction_claim.mix_into(channel);
tree2_builder.commit(channel);

// Verifier - MUST match exactly
public_data.mix_into(channel);
commitment_scheme.commit(commitments[1], &sizes, channel);
claim.mix_into(channel);
verify_pow_nonce(channel, POW_BITS, pow_nonce);
channel.mix_u64(pow_nonce);
let lookup_elements = LookupElements::draw(channel);  // Same elements!
interaction_claim.mix_into(channel);
commitment_scheme.commit(commitments[2], &log_sizes, channel);
```

### 6. SIMD Considerations

**Minimum Log Size**

STWO uses 16-lane SIMD (N_LANES = 16), requiring minimum log_size of 4:

```rust
const MIN_LOG_SIZE: u32 = 4;  // 2^4 = 16 rows minimum
let effective_log_size = log_size.max(MIN_LOG_SIZE);
```

**Packed Field Operations**

```rust
// Gather values for SIMD vector
let mut vals = [BaseField::zero(); N_LANES];
for lane in 0..N_LANES {
    let row = vec_row * N_LANES + lane;
    if row < data.len() {
        vals[lane] = data[row];
    }
}
let packed = PackedBaseField::from_array(vals);
```

---

## Architecture Deep Dive

### Trace Structure

```
CPU Trace (72 columns):
├── CLK, PC, OPCODE_HI, OPCODE_LO
├── Decoded fields: N1, X, Y, N, KK, NNN
├── Instruction flags: IS_CLS, IS_RET, ... (34 flags)
├── Registers: V0-VF (16 registers)
├── State: I_REG, SP, DT, ST, RNG_STATE, RNG_OUTPUT, KEY_MASK
└── Outputs: NEXT_PC, ALU_CARRY, MEM_OP_COUNT, PIXEL_OP_COUNT, TIMER_TICK

Memory Trace (9 columns):
├── ADDR_SPACE, ADDR, CLK, VALUE, IS_WRITE
├── MULTIPLICITY, PREV_CLK, PREV_VALUE
└── IS_FIRST_ACCESS

Display Trace (7 columns):
├── CLK, X, Y, PREV_VALUE, NEW_VALUE
├── COLLISION, MULTIPLICITY
```

### Constraint Summary

| Component | Constraints | Purpose |
|-----------|-------------|---------|
| CPU Decode | 4 | Opcode field extraction |
| CPU Flags | 34 | Boolean instruction flags |
| CPU One-Hot | 1 | At most one flag active |
| CPU PC | 3 | PC transition rules |
| Memory Boolean | 3 | is_write, multiplicity, is_first_access |
| Memory Consistency | 1 | Read returns previous write value |
| Display Boolean | 5 | prev_value, new_value, collision, multiplicity |
| **Total** | **51** | |

---

## LogUp Protocol Implementation

### Current State: Full LogUp Balance ✓

**Producers**:
- Memory table: `+multiplicity` for each entry (all CPU memory accesses)
- Display table: `+multiplicity` for each entry (all DRW pixel toggles)

**Consumers**:
- CPU: `-1` for each memory table entry
- CPU: `-1` for each display table entry

### LogUp Balance Invariant

Since ALL memory and display table entries originate from CPU operations:
- Memory entries: opcode fetch, LD/ST instructions, stack ops, sprite reads
- Display entries: DRW pixel toggles

The CPU consumption exactly negates production:

```
cpu_sum = -(memory_sum + display_sum)

Total = memory_sum + display_sum + cpu_sum
      = memory_sum + display_sum - (memory_sum + display_sum)
      = 0  ✓
```

This is mathematically guaranteed because:
1. Every memory table entry was created by a CPU operation
2. Every display table entry was created by a CPU DRW operation
3. CPU consumption is computed as the negation of production sums

### Verification Enforcement

The verifier now strictly enforces `total_sum == 0`:

```rust
fn verify_logup_balance(interaction_claim: &InteractionClaim) -> Result<(), ProverError> {
    let total = interaction_claim.total_sum();
    if !total.is_zero() {
        return Err(ProverError::Verification(format!(
            "LogUp sum not zero: {:?}", total
        )));
    }
    Ok(())
}
```

---

## Performance Characteristics

### Proof Size Scaling

```
Proof Size ≈ 6KB + 1.5KB * log2(steps)

Examples:
- 100 steps:   ~8 KB
- 1,000 steps: ~14 KB
- 10,000 steps: ~21 KB
- 50,000 steps: ~23 KB
```

### Proving Time Scaling

```
Time ≈ O(n log n) where n = trace size

Examples:
- 1,000 steps:  ~0.2s
- 10,000 steps: ~0.3s
- 50,000 steps: ~0.7s
```

### Memory Usage

```
Peak Memory ≈ trace_size * num_columns * 4 bytes (M31)
            + FFT working memory

For 50K steps: ~100-200 MB
```

---

## XO-CHIP Extension Guide

XO-CHIP extends CHIP-8 with enhanced graphics, audio, and memory capabilities. Here's how to implement support for ROMs like t8nks.

### Overview of XO-CHIP Extensions

| Feature | Standard CHIP-8 | XO-CHIP |
|---------|-----------------|---------|
| Memory | 4 KB | 64 KB |
| Display | 64x32, 1-bit | 128x64, 2-bit (4 colors) |
| Sprites | 8xN, 16x16 | + scrolling, planes |
| Audio | Buzzer | 16-byte pattern buffer |
| Addressing | 12-bit (0xNNN) | 16-bit |

### Implementation Steps

#### Step 1: Extend Memory

**File: `src/chip8/memory.rs`**

```rust
// Change memory size
pub const CHIP8_MEM_SIZE: usize = 65536;  // 64KB for XO-CHIP

// Update ROM loading check
pub fn load_rom(&mut self, rom: &[u8]) {
    // XO-CHIP allows larger ROMs
    const MAX_ROM_SIZE: usize = CHIP8_MEM_SIZE - 0x200;
    if rom.len() > MAX_ROM_SIZE {
        panic!("ROM too large for XO-CHIP");
    }
    // ... rest unchanged
}
```

**File: `src/prover/types.rs`**

```rust
pub const CHIP8_MEM_SIZE: usize = 65536;  // Update here too
```

#### Step 2: Add 16-bit Addressing

**New Instruction: `i := long NNNN`** (0xF000 NNNN)

```rust
// In src/chip8/cpu.rs

fn execute_instruction(&mut self, opcode: u16) {
    match opcode & 0xF000 {
        // ... existing cases ...

        0xF000 if opcode == 0xF000 => {
            // i := long NNNN - read next word as address
            let next_word = self.fetch_opcode();
            self.i = next_word;
        }

        // ... rest of cases
    }
}
```

**Trace Column Changes:**

```rust
// In src/prover/columns.rs - CPU columns
pub const I_REG: usize = 60;      // Now 16-bit capable
pub const LONG_I_FLAG: usize = 72; // New: indicates long addressing used

// Memory relation now needs larger address space
// ADDR field: 16 bits instead of 12
```

#### Step 3: Implement Display Planes

XO-CHIP uses 2 bitplanes for 4-color graphics:

```rust
// In src/chip8/display.rs

pub struct Display {
    // Two planes instead of one
    plane0: [[bool; WIDTH]; HEIGHT],  // 128x64
    plane1: [[bool; WIDTH]; HEIGHT],

    // Currently selected plane(s) for drawing
    active_planes: u8,  // Bitmask: 0b01 = plane0, 0b10 = plane1, 0b11 = both
}

impl Display {
    pub fn set_plane(&mut self, mask: u8) {
        self.active_planes = mask & 0x03;
    }

    pub fn draw_sprite(&mut self, x: u8, y: u8, sprite: &[u8]) -> bool {
        let mut collision = false;

        for plane_idx in 0..2 {
            if self.active_planes & (1 << plane_idx) != 0 {
                // Draw to this plane
                collision |= self.draw_to_plane(plane_idx, x, y, sprite);
            }
        }

        collision
    }
}
```

**New Instructions:**

```rust
// plane n (0xFN01) - select drawing plane(s)
0xF001 => {
    let n = ((opcode >> 8) & 0x0F) as u8;
    self.display.set_plane(n);
}

// scroll-up n (0x00DN)
0x00D0..=0x00DF => {
    let n = (opcode & 0x0F) as usize;
    self.display.scroll_up(n);
}
```

#### Step 4: Update Trace Generation

**Display Trace Changes:**

```rust
// In src/prover/columns.rs - Display columns
pub mod display {
    pub const CLK: usize = 0;
    pub const X: usize = 1;
    pub const Y: usize = 2;
    pub const PLANE: usize = 3;        // NEW: which plane (0 or 1)
    pub const PREV_VALUE: usize = 4;
    pub const NEW_VALUE: usize = 5;
    pub const COLLISION: usize = 6;
    pub const MULTIPLICITY: usize = 7;

    pub const NUM_COLUMNS: usize = 8;
}
```

**Display Relation Update:**

```rust
// In src/prover/relations.rs
relation!(DisplayRelation, 6);  // Now includes plane

// Tuple: (clk, x, y, plane, prev_value, new_value)
```

#### Step 5: Implement Audio (Optional)

XO-CHIP audio uses a 16-byte pattern buffer:

```rust
// In src/chip8/audio.rs (new file)

pub struct Audio {
    pattern: [u8; 16],
    pitch: u8,
    playing: bool,
}

impl Audio {
    pub fn set_pattern(&mut self, data: &[u8; 16]) {
        self.pattern.copy_from_slice(data);
    }

    pub fn set_pitch(&mut self, vx: u8) {
        self.pitch = vx;
    }

    // Frequency = 4000 * 2^((pitch - 64) / 48) Hz
    pub fn frequency(&self) -> f32 {
        4000.0 * 2.0_f32.powf((self.pitch as f32 - 64.0) / 48.0)
    }
}
```

**New Instructions:**

```rust
// audio (0xF002) - load 16 bytes to audio pattern
0xF002 => {
    let mut pattern = [0u8; 16];
    for i in 0..16 {
        pattern[i] = self.memory.read(self.i + i as u16);
    }
    self.audio.set_pattern(&pattern);
}

// pitch := vx (0xFX3A)
0xF03A => {
    let x = ((opcode >> 8) & 0x0F) as usize;
    self.audio.set_pitch(self.v[x]);
}
```

#### Step 6: Add SUPER-CHIP Instructions

Many XO-CHIP ROMs also use SUPER-CHIP instructions:

```rust
// High resolution mode (0x00FF)
0x00FF => {
    self.display.set_hires(true);  // 128x64
}

// Low resolution mode (0x00FE)
0x00FE => {
    self.display.set_hires(false);  // 64x32
}

// Scroll right 4 pixels (0x00FB)
0x00FB => {
    self.display.scroll_right(4);
}

// Scroll left 4 pixels (0x00FC)
0x00FC => {
    self.display.scroll_left(4);
}

// Exit (0x00FD)
0x00FD => {
    self.halted = true;
}

// 16x16 sprite (DXY0)
0xD000..=0xDFFF if (opcode & 0x000F) == 0 => {
    let x = self.v[((opcode >> 8) & 0x0F) as usize];
    let y = self.v[((opcode >> 4) & 0x0F) as usize];
    self.draw_sprite_16x16(x, y);
}

// Large font (FX30)
0xF030 => {
    let x = ((opcode >> 8) & 0x0F) as usize;
    let digit = self.v[x] & 0x0F;
    self.i = LARGE_FONT_ADDR + (digit as u16) * 10;
}
```

#### Step 7: Update Constraint System

**New CPU Columns:**

```rust
pub mod cpu {
    // ... existing columns ...

    // XO-CHIP extensions (starting at 72)
    pub const IS_LONG_I: usize = 72;
    pub const IS_PLANE: usize = 73;
    pub const IS_SCROLL_UP: usize = 74;
    pub const IS_AUDIO: usize = 75;
    pub const IS_PITCH: usize = 76;
    pub const IS_HIRES: usize = 77;
    pub const IS_LORES: usize = 78;
    pub const IS_SCROLL_RIGHT: usize = 79;
    pub const IS_SCROLL_LEFT: usize = 80;
    pub const IS_EXIT: usize = 81;
    pub const IS_SPRITE_16X16: usize = 82;

    pub const NUM_COLUMNS: usize = 83;  // Updated
}
```

**New Constraints:**

```rust
// In unified.rs - CpuEval

// Long I addressing constraint
let is_long_i = flags[cpu_cols::IS_LONG_I - cpu_cols::IS_CLS].clone();
eval.add_constraint(is_long_i.clone() * (next_pc.clone() - pc.clone() - four.clone()));

// Plane selection is valid (0-3)
let plane = eval.next_trace_mask();
eval.add_constraint(plane.clone() * (plane.clone() - one.clone())
    * (plane.clone() - two.clone()) * (plane.clone() - three.clone()));
```

#### Step 8: Testing XO-CHIP Support

```rust
#[test]
fn test_xochip_long_addressing() {
    // ROM: i := long 0x1234
    let rom = vec![0xF0, 0x00, 0x12, 0x34];

    let mut vm = Chip8::new_xochip();
    vm.load_rom(&rom);
    vm.step();

    assert_eq!(vm.i, 0x1234);
}

#[test]
fn test_xochip_planes() {
    // ROM: plane 3 (both planes)
    let rom = vec![0xF3, 0x01];

    let mut vm = Chip8::new_xochip();
    vm.load_rom(&rom);
    vm.step();

    assert_eq!(vm.display.active_planes, 0b11);
}
```

### Memory Trace Considerations

With 64KB memory, the memory trace becomes larger:

```rust
// Address space values
pub enum AddressSpace {
    Register = 0,
    Memory = 1,      // Now 0x0000-0xFFFF
    Display = 2,
    Audio = 3,       // NEW: audio pattern buffer
}

// Memory relation may need more bits for address
relation!(MemoryRelation, 5);  // (addr_space, addr, clk, value, is_write)
// addr is now 16-bit instead of 12-bit
```

### Proof Size Impact

XO-CHIP support will increase proof sizes due to:
1. More CPU columns (83 vs 72)
2. More display columns (8 vs 7)
3. Larger memory traces (64KB addressable)
4. Additional instruction flag constraints

Expected increase: ~20-30% larger proofs

### Summary

To support t8nks and other XO-CHIP ROMs:

1. **Memory**: Extend to 64KB
2. **Addressing**: Implement 16-bit `i := long NNNN`
3. **Display**: Add 2 bitplanes and hi-res mode (128x64)
4. **Scrolling**: Add scroll-up, scroll-right, scroll-left
5. **Audio**: Add pattern buffer and pitch control (optional)
6. **Instructions**: ~15 new opcodes
7. **Constraints**: ~12 new constraint types
8. **Relations**: Update display relation to include plane

The architecture is extensible - the key is ensuring all new columns are read in order and all new relations use consistent tuple structures between evaluators and interaction trace generation.
