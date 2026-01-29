# Configuration

This document describes the CHIP-8 configuration options and compatibility quirks.

## Overview

CHIP-8 implementations historically varied in behavior for several instructions. This crate provides configuration flags to match different interpreter behaviors.

## Configuration Structure

```rust
pub struct Chip8Config {
    pub shift_uses_vy: bool,
    pub load_store_increments_i: bool,
    pub set_vf_on_i_overflow: bool,
    pub timer_tick_policy: TimerTickPolicy,
}
```

## Quirk Flags

### `shift_uses_vy`

Controls the source operand for shift instructions (`8xy6` and `8xyE`).

| Value | Behavior |
|-------|----------|
| `true` | `SHR Vx, Vy` shifts Vy and stores in Vx (original COSMAC VIP) |
| `false` | `SHR Vx` shifts Vx in place (modern interpreters) |

**Default:** `false`

**Affected instructions:**
- `8xy6` (SHR): `Vx = Vy >> 1` vs `Vx = Vx >> 1`
- `8xyE` (SHL): `Vx = Vy << 1` vs `Vx = Vx << 1`

### `load_store_increments_i`

Controls whether `Fx55` and `Fx65` modify the I register.

| Value | Behavior |
|-------|----------|
| `true` | I increments by x+1 after load/store (original behavior) |
| `false` | I remains unchanged (modern behavior) |

**Default:** `true`

**Affected instructions:**
- `Fx55` (LD [I], Vx): Store V0..Vx at I, then I += x+1
- `Fx65` (LD Vx, [I]): Load V0..Vx from I, then I += x+1

### `set_vf_on_i_overflow`

Controls whether `Fx1E` sets VF on overflow.

| Value | Behavior |
|-------|----------|
| `true` | VF = 1 if I + Vx > 0xFFF (Amiga interpreter) |
| `false` | VF unchanged (most interpreters) |

**Default:** `false`

**Affected instruction:**
- `Fx1E` (ADD I, Vx)

## Timer Tick Policy

```rust
pub enum TimerTickPolicy {
    Explicit,
    EveryInstruction,
}
```

### `Explicit`

The caller specifies whether a 60Hz tick occurred via the `timer_tick` parameter:

```rust
vm.step(timer_tick: true, witness)?;  // Decrement timers
vm.step(timer_tick: false, witness)?; // Don't decrement
```

**Use case:** zkVM traces where timing is explicit witness data.

### `EveryInstruction`

Timers decrement on every executed instruction:

```rust
vm.step(_, witness)?;  // Always decrements timers
```

**Use case:** Simple testing, quick execution.

**Default:** `Explicit`

## Default Configuration

```rust
impl Default for Chip8Config {
    fn default() -> Self {
        Self {
            shift_uses_vy: false,
            load_store_increments_i: true,
            set_vf_on_i_overflow: false,
            timer_tick_policy: TimerTickPolicy::Explicit,
        }
    }
}
```

This default matches common modern CHIP-8 behavior while preserving the original load/store semantics.

## Configuration in Traces

The configuration is stored in the trace:

```rust
pub struct Trace {
    pub cfg: Chip8Config,  // Used during generation
    // ...
}
```

The verifier uses the same configuration from the trace, ensuring consistent replay.

## Common Configurations

### Original COSMAC VIP

```rust
Chip8Config {
    shift_uses_vy: true,
    load_store_increments_i: true,
    set_vf_on_i_overflow: false,
    timer_tick_policy: TimerTickPolicy::Explicit,
}
```

### Modern (CHIP-48 / SCHIP style)

```rust
Chip8Config {
    shift_uses_vy: false,
    load_store_increments_i: false,
    set_vf_on_i_overflow: false,
    timer_tick_policy: TimerTickPolicy::Explicit,
}
```

### Amiga

```rust
Chip8Config {
    shift_uses_vy: false,
    load_store_increments_i: true,
    set_vf_on_i_overflow: true,
    timer_tick_policy: TimerTickPolicy::Explicit,
}
```

## Quirk Detection

Some ROMs are sensitive to specific quirks. Common test ROMs:

| Test ROM | Tests |
|----------|-------|
| test_opcode.ch8 | General instruction correctness |
| chip8-test-suite | Quirk-specific tests |
| BC_test.ch8 | Conditional branching |

## Usage

```rust
use chip8_stwo_vm::chip8::{Chip8, Chip8Config, TimerTickPolicy};

// Custom configuration
let cfg = Chip8Config {
    shift_uses_vy: true,  // COSMAC VIP style
    load_store_increments_i: true,
    set_vf_on_i_overflow: false,
    timer_tick_policy: TimerTickPolicy::Explicit,
};

let mut vm = Chip8::new(cfg);
vm.load_rom(&rom);
```
