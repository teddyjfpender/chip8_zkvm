# STWO Integration

This document describes the ZK proving implementation using the STWO proving system.

## Overview

STWO is a Circle STARK proving system that uses the FRI protocol over the M31 (Mersenne-31) field. This crate provides a complete proving pipeline for CHIP-8 execution.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                           WHAT IS STWO?                                      │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  STWO = "STark With cOnstraint framework"                                    │
│                                                                              │
│  Key Components:                                                             │
│                                                                              │
│  ┌─────────────────────┐                                                    │
│  │   M31 Field         │  Prime field with p = 2^31 - 1 = 2,147,483,647    │
│  │   (Mersenne-31)     │  Efficient arithmetic (no division needed)         │
│  └─────────────────────┘                                                    │
│           │                                                                  │
│           ▼                                                                  │
│  ┌─────────────────────┐                                                    │
│  │   Circle Domain     │  Evaluation points on the unit circle              │
│  │                     │  Better FFT properties than standard domains       │
│  └─────────────────────┘                                                    │
│           │                                                                  │
│           ▼                                                                  │
│  ┌─────────────────────┐                                                    │
│  │   FRI Protocol      │  Fast Reed-Solomon IOP of Proximity               │
│  │                     │  Proves polynomial commitment correctness          │
│  └─────────────────────┘                                                    │
│           │                                                                  │
│           ▼                                                                  │
│  ┌─────────────────────┐                                                    │
│  │   Fiat-Shamir       │  Transforms interactive proof → non-interactive   │
│  │   Transform         │  Uses Blake2s for randomness extraction           │
│  └─────────────────────┘                                                    │
│                                                                              │
│  Security: 100+ bits of security with standard parameters                   │
│  Proof Size: ~50-200 KB for typical CHIP-8 traces                          │
│  Verification: Sub-second on modern hardware                                │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Enabling STWO

The prover module is feature-gated:

```bash
# Build with STWO support
cargo build --release --features stwo

# Run tests with STWO
cargo test --features stwo

# Generate a proof
cargo run --release --features stwo -- run roms/demo.ch8 --steps 100 --prove
```

Dependencies added:
- `stwo` - Core proving system (field types, FRI)
- `stwo-constraint-framework` - AIR definition utilities
- `blake2` - Cryptographic hashing for ROM commitment

## Proving Pipeline Overview

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                           PROVING PIPELINE                                   │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   ┌──────────────┐                                                          │
│   │  Execution   │   Vec<TraceRow> with per-instruction witness             │
│   │    Trace     │                                                          │
│   └──────┬───────┘                                                          │
│          │                                                                   │
│          ▼                                                                   │
│   ┌──────────────────────────────────────────────────────────────────────┐  │
│   │  PHASE 1: TRACE GENERATION (trace_gen.rs)                            │  │
│   │                                                                      │  │
│   │  • Convert TraceRow[] → columnar tables (M31 field elements)        │  │
│   │  • CPU Table: 72 columns, one row per instruction                   │  │
│   │  • Memory Table: sorted memory access log                           │  │
│   │  • Display Table: pixel operation log                               │  │
│   │  • Compute Blake2s hash of ROM → rom_commitment                     │  │
│   └──────────────────────────────────────────────────────────────────────┘  │
│          │                                                                   │
│          │  RawTraces { cpu, memory, display }                              │
│          ▼                                                                   │
│   ┌──────────────────────────────────────────────────────────────────────┐  │
│   │  PHASE 2: DOMAIN EXTENSION & COMMITMENT                              │  │
│   │                                                                      │  │
│   │  • Pad each table to power-of-2 rows                                │  │
│   │  • Extend to Circle evaluation domain                               │  │
│   │  • Build Merkle tree for each trace                                 │  │
│   │  • Mix Merkle roots into Fiat-Shamir channel                        │  │
│   │                                                                      │  │
│   │  ┌─────────────┐   ┌─────────────┐   ┌─────────────┐                │  │
│   │  │   Tree 0    │   │   Tree 1    │   │   Tree 2    │                │  │
│   │  │ Preprocessed│   │ Main Trace  │   │ Interaction │                │  │
│   │  │   (empty)   │   │(CPU+Mem+Disp)│  │  (LogUp)    │                │  │
│   │  └──────┬──────┘   └──────┬──────┘   └──────┬──────┘                │  │
│   │         │                 │                 │                        │  │
│   │         └────────┬────────┴────────┬────────┘                        │  │
│   │                  ▼                 ▼                                  │  │
│   │         Merkle Roots mixed into Blake2s channel                      │  │
│   └──────────────────────────────────────────────────────────────────────┘  │
│          │                                                                   │
│          │  Channel with committed randomness                               │
│          ▼                                                                   │
│   ┌──────────────────────────────────────────────────────────────────────┐  │
│   │  PHASE 3: PROOF OF WORK                                              │  │
│   │                                                                      │  │
│   │  • Grind nonce until Hash(channel_state || nonce) has K leading 0s  │  │
│   │  • Prevents grinding attacks on Fiat-Shamir randomness              │  │
│   │  • K = POW_BITS (typically 12-20 bits)                              │  │
│   └──────────────────────────────────────────────────────────────────────┘  │
│          │                                                                   │
│          │  pow_nonce                                                       │
│          ▼                                                                   │
│   ┌──────────────────────────────────────────────────────────────────────┐  │
│   │  PHASE 4: LOOKUP ELEMENTS & INTERACTION TRACE                        │  │
│   │                                                                      │  │
│   │  • Draw random lookup elements from channel                         │  │
│   │  • Generate LogUp fractions for memory/display consistency          │  │
│   │  • Compute interaction trace (cumulative sums)                      │  │
│   │  • Final sum must be zero for valid trace                           │  │
│   └──────────────────────────────────────────────────────────────────────┘  │
│          │                                                                   │
│          │  InteractionClaim { claimed_sum }                                │
│          ▼                                                                   │
│   ┌──────────────────────────────────────────────────────────────────────┐  │
│   │  PHASE 5: CONSTRAINT COMPOSITION                                     │  │
│   │                                                                      │  │
│   │  • Evaluate all AIR constraints at each row                         │  │
│   │  • Combine with random α coefficients from channel                  │  │
│   │  • Divide by vanishing polynomial Z_H(x)                            │  │
│   │  • Result: composition polynomial C(x)                              │  │
│   │                                                                      │  │
│   │       C(x) = Σᵢ αᵢ · constraintᵢ(x) / Z_H(x)                       │  │
│   │                                                                      │  │
│   └──────────────────────────────────────────────────────────────────────┘  │
│          │                                                                   │
│          │  Composition polynomial                                          │
│          ▼                                                                   │
│   ┌──────────────────────────────────────────────────────────────────────┐  │
│   │  PHASE 6: FRI PROTOCOL                                               │  │
│   │                                                                      │  │
│   │  Fold polynomial repeatedly until constant:                          │  │
│   │                                                                      │  │
│   │  Round 0 ─────► Round 1 ─────► ... ─────► Round k ─────► Constant   │  │
│   │  (commit)       (commit)                 (commit)        (reveal)    │  │
│   │                                                                      │  │
│   │  Query phase: Open Merkle paths at random points                    │  │
│   │  Verifier checks consistency between rounds                         │  │
│   └──────────────────────────────────────────────────────────────────────┘  │
│          │                                                                   │
│          ▼                                                                   │
│   ┌──────────────┐                                                          │
│   │  Chip8Proof  │   Serialized proof + public data + claims               │
│   │  (~50-200KB) │                                                          │
│   └──────────────┘                                                          │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Trace Column Layout

### CPU Table (72 Columns)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                            CPU TABLE LAYOUT                                  │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  Each row represents one instruction execution:                              │
│                                                                              │
│  ┌────────────────────────────────────────────────────────────────────────┐ │
│  │ Core State (26 columns)                                                │ │
│  ├────────────────────────────────────────────────────────────────────────┤ │
│  │                                                                        │ │
│  │  Col 0   │ clk        │ Step counter (0, 1, 2, ...)                   │ │
│  │  Col 1   │ pc         │ Program counter (0x200 - 0xFFF)               │ │
│  │  Col 2-3 │ opcode_hi  │ High byte of fetched opcode                   │ │
│  │          │ opcode_lo  │ Low byte of fetched opcode                    │ │
│  │  Col 4-9 │ n1,x,y,n   │ Decoded nibbles from opcode                   │ │
│  │          │ kk, nnn    │ Decoded byte and address fields               │ │
│  │  Col 10-25│ v0..vf    │ General registers V0 through VF               │ │
│  │  Col 26  │ i_reg      │ Index register I                              │ │
│  │  Col 27  │ sp         │ Stack pointer (0-15)                          │ │
│  │  Col 28  │ dt         │ Delay timer                                   │ │
│  │  Col 29  │ st         │ Sound timer                                   │ │
│  │  Col 30  │ rng_state  │ RNG internal state                            │ │
│  │  Col 31  │ rng_output │ RNG byte for Cxkk (0 otherwise)               │ │
│  │  Col 32  │ key_mask   │ 16-bit keyboard state                         │ │
│  │  Col 33  │ timer_tick │ 1 if timers decremented this step             │ │
│  └────────────────────────────────────────────────────────────────────────┘ │
│                                                                              │
│  ┌────────────────────────────────────────────────────────────────────────┐ │
│  │ Instruction Flags (35 columns, one-hot encoding)                       │ │
│  ├────────────────────────────────────────────────────────────────────────┤ │
│  │                                                                        │ │
│  │  Col 34  │ is_cls       │ 00E0 Clear screen                           │ │
│  │  Col 35  │ is_ret       │ 00EE Return                                 │ │
│  │  Col 36  │ is_jp        │ 1nnn Jump                                   │ │
│  │  Col 37  │ is_call      │ 2nnn Call                                   │ │
│  │  Col 38  │ is_se_byte   │ 3xkk Skip if Vx == kk                       │ │
│  │  Col 39  │ is_sne_byte  │ 4xkk Skip if Vx != kk                       │ │
│  │  Col 40  │ is_se_vy     │ 5xy0 Skip if Vx == Vy                       │ │
│  │  Col 41  │ is_ld_byte   │ 6xkk Vx = kk                                │ │
│  │  Col 42  │ is_add_byte  │ 7xkk Vx += kk                               │ │
│  │  Col 43  │ is_ld_vy     │ 8xy0 Vx = Vy                                │ │
│  │  Col 44  │ is_or        │ 8xy1 Vx |= Vy                               │ │
│  │  Col 45  │ is_and       │ 8xy2 Vx &= Vy                               │ │
│  │  Col 46  │ is_xor       │ 8xy3 Vx ^= Vy                               │ │
│  │  Col 47  │ is_add_vy    │ 8xy4 Vx += Vy                               │ │
│  │  Col 48  │ is_sub       │ 8xy5 Vx -= Vy                               │ │
│  │  Col 49  │ is_shr       │ 8xy6 Vx >>= 1                               │ │
│  │  Col 50  │ is_subn      │ 8xy7 Vx = Vy - Vx                           │ │
│  │  Col 51  │ is_shl       │ 8xyE Vx <<= 1                               │ │
│  │  Col 52  │ is_sne_vy    │ 9xy0 Skip if Vx != Vy                       │ │
│  │  Col 53  │ is_ld_i      │ Annn I = nnn                                │ │
│  │  Col 54  │ is_jp_v0     │ Bnnn JP V0+nnn                              │ │
│  │  Col 55  │ is_rnd       │ Cxkk Random                                 │ │
│  │  Col 56  │ is_drw       │ Dxyn Draw sprite                            │ │
│  │  Col 57  │ is_skp       │ Ex9E Skip if key pressed                    │ │
│  │  Col 58  │ is_sknp      │ ExA1 Skip if key not pressed                │ │
│  │  Col 59  │ is_ld_vx_dt  │ Fx07 Vx = DT                                │ │
│  │  Col 60  │ is_ld_vx_k   │ Fx0A Wait for key                           │ │
│  │  Col 61  │ is_ld_dt_vx  │ Fx15 DT = Vx                                │ │
│  │  Col 62  │ is_ld_st_vx  │ Fx18 ST = Vx                                │ │
│  │  Col 63  │ is_add_i_vx  │ Fx1E I += Vx                                │ │
│  │  Col 64  │ is_ld_f_vx   │ Fx29 I = font[Vx]                           │ │
│  │  Col 65  │ is_ld_b_vx   │ Fx33 BCD                                    │ │
│  │  Col 66  │ is_ld_i_vx   │ Fx55 Store regs                             │ │
│  │  Col 67  │ is_ld_vx_i   │ Fx65 Load regs                              │ │
│  │  Col 68  │ is_other     │ Unknown/invalid                             │ │
│  └────────────────────────────────────────────────────────────────────────┘ │
│                                                                              │
│  ┌────────────────────────────────────────────────────────────────────────┐ │
│  │ Operation Counters (3 columns)                                         │ │
│  ├────────────────────────────────────────────────────────────────────────┤ │
│  │  Col 69  │ mem_op_count    │ Memory operations this step              │ │
│  │  Col 70  │ pixel_op_count  │ Pixel operations this step               │ │
│  │  Col 71  │ reserved        │ Future use                               │ │
│  └────────────────────────────────────────────────────────────────────────┘ │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Example CPU Table Row

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                     EXAMPLE: LD V3, 0x42 (opcode 0x6342)                     │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  Instruction at PC=0x204: Set V3 = 0x42                                     │
│                                                                              │
│  ┌───────────────────────────────────────────────────────────────────────┐  │
│  │ Column        │ Value   │ Explanation                                 │  │
│  ├───────────────┼─────────┼─────────────────────────────────────────────┤  │
│  │ clk           │ 2       │ This is step #2                             │  │
│  │ pc            │ 0x204   │ Instruction fetched from 0x204              │  │
│  │ opcode_hi     │ 0x63    │ High byte                                   │  │
│  │ opcode_lo     │ 0x42    │ Low byte                                    │  │
│  │ n1            │ 0x6     │ First nibble (instruction type)             │  │
│  │ x             │ 0x3     │ Register index (V3)                         │  │
│  │ y             │ 0x4     │ Not used for this instruction               │  │
│  │ n             │ 0x2     │ Low nibble                                  │  │
│  │ kk            │ 0x42    │ Immediate value                             │  │
│  │ nnn           │ 0x342   │ Full address (not used)                     │  │
│  │ v0..v2        │ 0       │ Registers before (unchanged)                │  │
│  │ v3            │ 0       │ Register BEFORE execution                   │  │
│  │ v4..vf        │ 0       │ Other registers (unchanged)                 │  │
│  │ is_ld_byte    │ 1       │ This IS a 6xkk instruction                  │  │
│  │ all other is_ │ 0       │ Not other instruction types                 │  │
│  │ mem_op_count  │ 2       │ 2 reads for opcode fetch                    │  │
│  │ pixel_op_count│ 0       │ No display operations                       │  │
│  └───────────────┴─────────┴─────────────────────────────────────────────┘  │
│                                                                              │
│  Transition constraint for is_ld_byte:                                      │
│                                                                              │
│      is_ld_byte * (v3_next - kk) = 0                                        │
│                                                                              │
│  If is_ld_byte=1, then v3_next must equal kk (0x42)                         │
│  If is_ld_byte=0, this constraint is trivially satisfied                    │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Memory Table (9 Columns)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                         MEMORY TABLE LAYOUT                                  │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  Sorted by (addr_space, addr, clk) for efficient lookup:                    │
│                                                                              │
│  ┌───────────────────────────────────────────────────────────────────────┐  │
│  │ Col │ Name           │ Description                                    │  │
│  ├─────┼────────────────┼────────────────────────────────────────────────┤  │
│  │  0  │ addr_space     │ 0 = Memory, 1 = Stack                          │  │
│  │  1  │ addr           │ Memory address (0x000 - 0xFFF or 0xFFFF)       │  │
│  │  2  │ clk            │ Step when access occurred                      │  │
│  │  3  │ value          │ Byte value read or written                     │  │
│  │  4  │ is_write       │ 0 = read, 1 = write                            │  │
│  │  5  │ multiplicity   │ LogUp multiplicity (usually 1)                 │  │
│  │  6  │ prev_clk       │ Clock of previous access to same address       │  │
│  │  7  │ prev_value     │ Value at previous access                       │  │
│  │  8  │ is_first_access│ 1 if first access to this address              │  │
│  └─────┴────────────────┴────────────────────────────────────────────────┘  │
│                                                                              │
│  Example entries for fetching opcode 0x6342 at PC=0x204:                    │
│                                                                              │
│  ┌──────────┬──────┬─────┬───────┬──────────┬──────┬──────────┬──────────┐ │
│  │addr_space│ addr │ clk │ value │ is_write │ mult │ prev_clk │prev_value│ │
│  ├──────────┼──────┼─────┼───────┼──────────┼──────┼──────────┼──────────┤ │
│  │    0     │ 0204 │  2  │ 0x63  │    0     │  1   │    0     │  0x63    │ │
│  │    0     │ 0205 │  2  │ 0x42  │    0     │  1   │    0     │  0x42    │ │
│  └──────────┴──────┴─────┴───────┴──────────┴──────┴──────────┴──────────┘ │
│                                                                              │
│  Read Consistency Constraint:                                               │
│  If is_write = 0 (read) and same address as previous access:               │
│      value must equal prev_value                                            │
│                                                                              │
│  This ensures reads return the most recently written value.                 │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Display Table (7 Columns)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                         DISPLAY TABLE LAYOUT                                 │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  One row per pixel toggled during sprite drawing:                           │
│                                                                              │
│  ┌───────────────────────────────────────────────────────────────────────┐  │
│  │ Col │ Name         │ Description                                      │  │
│  ├─────┼──────────────┼──────────────────────────────────────────────────┤  │
│  │  0  │ clk          │ Step when pixel was toggled                      │  │
│  │  1  │ x            │ X coordinate (0-63 or 0-127)                     │  │
│  │  2  │ y            │ Y coordinate (0-31 or 0-63)                      │  │
│  │  3  │ prev_value   │ Pixel state before XOR (0 or 1)                  │  │
│  │  4  │ new_value    │ Pixel state after XOR (0 or 1)                   │  │
│  │  5  │ collision    │ 1 if pixel was turned off (prev=1, sprite=1)    │  │
│  │  6  │ multiplicity │ LogUp multiplicity (usually 1)                   │  │
│  └─────┴──────────────┴──────────────────────────────────────────────────┘  │
│                                                                              │
│  Example: Drawing sprite byte 0xF0 (████░░░░) at (10, 5):                   │
│                                                                              │
│  ┌─────┬────┬────┬────────────┬───────────┬───────────┬──────┐             │
│  │ clk │ x  │ y  │ prev_value │ new_value │ collision │ mult │             │
│  ├─────┼────┼────┼────────────┼───────────┼───────────┼──────┤             │
│  │  2  │ 10 │  5 │     0      │     1     │     0     │  1   │             │
│  │  2  │ 11 │  5 │     0      │     1     │     0     │  1   │             │
│  │  2  │ 12 │  5 │     0      │     1     │     0     │  1   │             │
│  │  2  │ 13 │  5 │     0      │     1     │     0     │  1   │             │
│  └─────┴────┴────┴────────────┴───────────┴───────────┴──────┘             │
│                                                                              │
│  XOR Constraint:                                                            │
│      new_value = prev_value XOR sprite_bit                                  │
│                                                                              │
│  In field arithmetic (for binary values):                                   │
│      new_value = prev_value + sprite_bit - 2 * prev_value * sprite_bit     │
│                                                                              │
│  Collision Constraint:                                                       │
│      collision = prev_value * sprite_bit * (1 - new_value)                  │
│      (collision = 1 iff prev=1 AND sprite=1 AND new=0)                      │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## LogUp Protocol

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                           LOGUP PROTOCOL                                     │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  LogUp proves that two multisets are equal via fractional sums.             │
│                                                                              │
│  Key Idea:                                                                  │
│  ─────────                                                                  │
│  For random element α and multisets A, B:                                   │
│                                                                              │
│      Σ 1/(α - a) = Σ 1/(α - b)   ⟺   A = B (as multisets)                  │
│      a∈A          b∈B                                                       │
│                                                                              │
│                                                                              │
│  Memory Consistency via LogUp:                                              │
│  ─────────────────────────────────                                          │
│                                                                              │
│  ┌──────────────────────────────────────────────────────────────────────┐   │
│  │                          CPU Table                                   │   │
│  │                                                                      │   │
│  │  For each memory operation at step clk:                             │   │
│  │                                                                      │   │
│  │      fraction = -1 / combine(lookup_elements, [addr, clk, val, rw]) │   │
│  │                                                                      │   │
│  │  CPU "consumes" each memory access (negative contribution)          │   │
│  └──────────────────────────────────────────────────────────────────────┘   │
│                          │                                                   │
│                          │ Sum of CPU fractions = -N                        │
│                          │ (where N = total memory accesses)                │
│                          ▼                                                   │
│  ┌──────────────────────────────────────────────────────────────────────┐   │
│  │                        Memory Table                                  │   │
│  │                                                                      │   │
│  │  For each entry:                                                    │   │
│  │                                                                      │   │
│  │      fraction = +1 / combine(lookup_elements, [addr, clk, val, rw]) │   │
│  │                                                                      │   │
│  │  Memory table "produces" each access (positive contribution)        │   │
│  └──────────────────────────────────────────────────────────────────────┘   │
│                          │                                                   │
│                          │ Sum of Memory fractions = +N                     │
│                          ▼                                                   │
│  ┌──────────────────────────────────────────────────────────────────────┐   │
│  │                        TOTAL SUM = 0                                 │   │
│  │                                                                      │   │
│  │  If and only if every CPU memory access has a matching entry        │   │
│  │  in the Memory table with identical (addr, clk, value, is_write).   │   │
│  │                                                                      │   │
│  │  This proves:                                                        │   │
│  │  • Every read returned the correct value                            │   │
│  │  • No memory accesses were fabricated                               │   │
│  │  • Memory consistency across all instructions                       │   │
│  └──────────────────────────────────────────────────────────────────────┘   │
│                                                                              │
│                                                                              │
│  Lookup Element Combination:                                                │
│  ───────────────────────────                                                │
│                                                                              │
│  lookup_elements = [α₀, α₁, α₂, α₃, α₄] (drawn from Fiat-Shamir)          │
│                                                                              │
│  combine(elements, [addr_space, addr, clk, value, is_write]) =              │
│      α₀ + α₁·addr_space + α₂·addr + α₃·clk + α₄·value + α₅·is_write       │
│                                                                              │
│  This linear combination makes each access tuple unique with high prob.    │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## AIR Constraints

### Constraint Types

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                           AIR CONSTRAINT TYPES                               │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  1. BOUNDARY CONSTRAINTS (first/last row only)                              │
│  ─────────────────────────────────────────────                              │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  // First row: PC must be 0x200                                     │    │
│  │  eval.add_constraint_first_row(pc - M31::from(0x200));              │    │
│  │                                                                     │    │
│  │  // Last row: PC must match claimed final state                     │    │
│  │  eval.add_constraint_last_row(pc - public_data.final_pc);           │    │
│  │                                                                     │    │
│  │  // First row: All registers must be zero                           │    │
│  │  for i in 0..16 {                                                   │    │
│  │      eval.add_constraint_first_row(v[i]);                           │    │
│  │  }                                                                  │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
│                                                                              │
│  2. TRANSITION CONSTRAINTS (row i → row i+1)                                │
│  ───────────────────────────────────────────                                │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  // If instruction is 6xkk (LD Vx, byte), then V[x] becomes kk      │    │
│  │  eval.add_constraint(                                               │    │
│  │      is_ld_byte * (v_next[x] - kk)                                  │    │
│  │  );                                                                 │    │
│  │                                                                     │    │
│  │  // If instruction is jump (1nnn), PC becomes nnn                   │    │
│  │  eval.add_constraint(                                               │    │
│  │      is_jp * (pc_next - nnn)                                        │    │
│  │  );                                                                 │    │
│  │                                                                     │    │
│  │  // If no jump/call/ret, PC advances by 2                           │    │
│  │  let is_sequential = 1 - is_jp - is_call - is_ret - is_skip_taken; │    │
│  │  eval.add_constraint(                                               │    │
│  │      is_sequential * (pc_next - pc - 2)                             │    │
│  │  );                                                                 │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
│                                                                              │
│  3. CONSISTENCY CONSTRAINTS (within single row)                             │
│  ─────────────────────────────────────────────                              │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  // Instruction flags must be one-hot (exactly one flag is 1)       │    │
│  │  let sum_flags = is_cls + is_ret + is_jp + ... + is_other;          │    │
│  │  eval.add_constraint(sum_flags - 1);                                │    │
│  │                                                                     │    │
│  │  // Each flag must be boolean (0 or 1)                              │    │
│  │  eval.add_constraint(is_cls * (is_cls - 1));  // is_cls² = is_cls  │    │
│  │  eval.add_constraint(is_ret * (is_ret - 1));                        │    │
│  │  // ... for all flags                                               │    │
│  │                                                                     │    │
│  │  // Opcode decode consistency                                       │    │
│  │  eval.add_constraint(                                               │    │
│  │      opcode_hi * 256 + opcode_lo - (n1*4096 + x*256 + y*16 + n)    │    │
│  │  );                                                                 │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Constraint Summary

| Component | Constraints | Description |
|-----------|-------------|-------------|
| **CPU** | 42 | Opcode decode, flag validity, PC transitions, register updates, timer handling |
| **Memory** | 4 | Boolean flags, read consistency, clock ordering |
| **Display** | 5 | Boolean flags, XOR property, collision detection |
| **Total** | 51 | All constraints combined |

## Verification Flow

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                          VERIFICATION FLOW                                   │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  Inputs: Chip8Proof, ROM bytes                                              │
│                                                                              │
│  ┌──────────────────────────────────────────────────────────────────────┐   │
│  │  STEP 1: ROM COMMITMENT CHECK                                        │   │
│  │                                                                      │   │
│  │  let computed_hash = Blake2s::hash(rom);                            │   │
│  │  assert_eq!(computed_hash, proof.public_data.rom_hash);             │   │
│  │                                                                      │   │
│  │  ✓ Ensures proof is for the claimed ROM                             │   │
│  │  ✗ Fails if ROM was modified or wrong ROM provided                  │   │
│  └──────────────────────────────────────────────────────────────────────┘   │
│                          │                                                   │
│                          ▼                                                   │
│  ┌──────────────────────────────────────────────────────────────────────┐   │
│  │  STEP 2: REPLAY FIAT-SHAMIR CHANNEL                                  │   │
│  │                                                                      │   │
│  │  let mut channel = Blake2sChannel::new();                           │   │
│  │  channel.mix(proof.public_data.serialize());                        │   │
│  │                                                                      │   │
│  │  // Read commitments from proof and mix into channel                │   │
│  │  for commitment in proof.commitments {                              │   │
│  │      channel.mix(commitment);                                       │   │
│  │  }                                                                  │   │
│  │                                                                      │   │
│  │  // Derive same random challenges as prover                         │   │
│  │  let lookup_elements = channel.draw_elements();                     │   │
│  │  let alpha_coeffs = channel.draw_coefficients();                    │   │
│  └──────────────────────────────────────────────────────────────────────┘   │
│                          │                                                   │
│                          ▼                                                   │
│  ┌──────────────────────────────────────────────────────────────────────┐   │
│  │  STEP 3: PROOF OF WORK CHECK                                         │   │
│  │                                                                      │   │
│  │  let hash = Blake2s::hash(channel.state || proof.pow_nonce);        │   │
│  │  assert!(hash.leading_zeros() >= POW_BITS);                         │   │
│  │                                                                      │   │
│  │  ✓ Prevents grinding attacks on Fiat-Shamir randomness             │   │
│  └──────────────────────────────────────────────────────────────────────┘   │
│                          │                                                   │
│                          ▼                                                   │
│  ┌──────────────────────────────────────────────────────────────────────┐   │
│  │  STEP 4: LOGUP SUM CHECK                                             │   │
│  │                                                                      │   │
│  │  assert_eq!(proof.interaction_claim.total_sum(), QM31::zero());     │   │
│  │                                                                      │   │
│  │  ✓ Memory operations are consistent                                 │   │
│  │  ✓ Display operations are consistent                                │   │
│  │  ✗ Fails if any memory read returned wrong value                    │   │
│  │  ✗ Fails if any fabricated operations                               │   │
│  └──────────────────────────────────────────────────────────────────────┘   │
│                          │                                                   │
│                          ▼                                                   │
│  ┌──────────────────────────────────────────────────────────────────────┐   │
│  │  STEP 5: STARK VERIFICATION (stwo::verify)                           │   │
│  │                                                                      │   │
│  │  • Verify Merkle tree commitments                                   │   │
│  │  • Check FRI folding consistency at each round                      │   │
│  │  • Verify query responses match commitments                         │   │
│  │  • Check constraint evaluations at random query points              │   │
│  │                                                                      │   │
│  │  stwo::verify(components, channel, commitment_scheme, stark_proof)  │   │
│  │      .map_err(|e| ProverError::Verification(e))?;                   │   │
│  │                                                                      │   │
│  │  ✓ Execution trace satisfies all 51 AIR constraints                 │   │
│  │  ✗ Fails if any constraint was violated                             │   │
│  └──────────────────────────────────────────────────────────────────────┘   │
│                          │                                                   │
│                          ▼                                                   │
│                                                                              │
│                      ✓ PROOF VALID                                          │
│                                                                              │
│  The proof cryptographically attests that:                                  │
│  • The exact ROM was executed (Blake2s commitment)                          │
│  • Each instruction followed CHIP-8 semantics (CPU constraints)             │
│  • Memory reads returned previously written values (LogUp)                  │
│  • Display operations XOR'd pixels correctly (Display constraints)          │
│  • The final state is the authentic result                                  │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

## Public Data

The proof commits to public data that anyone can verify:

```rust
pub struct PublicData {
    pub initial_pc: u16,           // Always 0x200
    pub final_pc: u16,             // Where execution ended
    pub num_steps: u64,            // Instructions executed
    pub initial_registers: [u8; 16], // All zeros
    pub final_registers: [u8; 16],   // Ending register state
    pub initial_i: u16,            // Always 0
    pub final_i: u16,              // Ending I register
    pub rom_commitment: [u8; 32],  // Blake2s(ROM)
    pub rng_seed: u32,             // Initial RNG seed
}
```

## Performance

| Metric | Value | Notes |
|--------|-------|-------|
| Trace generation | ~50 kHz | Converting execution to columnar format |
| Proving | ~30-50 kHz typical | Depends on trace size and constraints |
| Verification | <1 second | Constant-time regardless of trace size |
| Proof size | ~50-200 KB | Scales logarithmically with trace size |

Throughput varies with step count due to power-of-2 padding. Best efficiency when steps match domain size (16, 32, 64, 128, 256, 512, 1024...).

## Resources

- [STWO Repository](https://github.com/starkware-libs/stwo)
- [Circle STARKs Paper](https://eprint.iacr.org/2024/278)
- [stark-v (RISC-V zkVM)](https://github.com/AntoineFONDEUR/stark-v) - Architectural reference
- [LogUp Paper](https://eprint.iacr.org/2022/1530)
