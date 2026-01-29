# Verification

This document describes the trace verification process and its relationship to zkVM constraint systems.

## Overview

The verifier replays an execution trace against a ROM, checking that every recorded event matches the expected behavior. This serves two purposes:

1. **Correctness Testing** - Validates that traces are well-formed
2. **Constraint Blueprint** - The verification logic maps directly to AIR constraints

## Verification Algorithm

```rust
pub fn verify_trace(rom: &[u8], trace: &Trace) -> Result<(), String>
```

The algorithm proceeds as follows:

### 1. Initialize Fresh VM

```rust
let mut vm = Chip8::with_seed(trace.cfg, trace.seed);
vm.load_rom(rom);
vm.set_rng_state(trace.seed);
```

### 2. Replay Each Step

For each `TraceRow` in the trace:

#### 2.1 Apply Input State

```rust
// Set keyboard state from witness
apply_key_mask(&mut vm, row.witness.key_mask);
```

#### 2.2 Compare Pre-State

```rust
// Verify CPU state matches
assert!(vm.state == row.state_before);

// Verify RNG state matches
assert!(vm.rng_state() == row.rng_state_before);

// Verify opcode matches memory
assert!(vm.mem.read_u16_be(vm.state.pc) == row.opcode);
```

#### 2.3 Execute Instruction

```rust
let mut wit = StepWitness::default();
let outcome = vm.step(row.witness.timer_tick, Some(&mut wit))?;
```

#### 2.4 Compare Outputs

```rust
// Verify outcome matches
assert!(outcome == row.outcome);

// Verify witness matches
compare_witness(&row.witness, &wit, row.step)?;
```

### 3. Verify Final State

```rust
assert!(vm.state == trace.final_state);
assert!(vm.rng_state() == trace.final_rng_state);
```

## Witness Comparison

The `compare_witness` function checks:

| Field | Check |
|-------|-------|
| `key_mask` | Input keyboard state matches |
| `timer_tick` | Timer decrement flag matches |
| `rng_byte` | RNG output matches (if `Cxkk` executed) |
| `key_consumed` | Key index matches (if `Fx0A` completed) |
| `mem_ops` | Memory operations match exactly |
| `pixel_ops` | Pixel toggles match exactly |

## Error Conditions

Verification fails if:

- State before any instruction doesn't match
- RNG state doesn't match
- Opcode in trace doesn't match memory contents
- Execution outcome differs
- Any witness field differs
- Final state doesn't match

Each error includes the step number and detailed mismatch information.

## Constraint Correspondence

Each verification check maps to an AIR constraint:

| Verification Check | Constraint Type |
|--------------------|-----------------|
| State transition | Transition constraints |
| Memory consistency | Permutation argument |
| RNG state update | Transition constraints |
| Display updates | Permutation/lookup argument |

### Example: State Transition

Native verification:
```rust
if vm.state.v[x] != expected {
    return Err("register mismatch");
}
```

AIR constraint (pseudocode):
```
constraint: v_next[x] - expected = 0
```

### Example: Memory Read Consistency

Native verification:
```rust
let expected = vm.mem.read_u8(addr);
if wit.value != expected {
    return Err("memory mismatch");
}
```

AIR constraint:
```
// Permutation argument between CPU memory reads
// and memory table ensuring address-value pairs match
logup_argument(cpu_reads, memory_table)
```

## Verification Complexity

Per-step verification cost:

| Operation | Complexity |
|-----------|------------|
| State comparison | O(1) - fixed register count |
| Memory ops comparison | O(m) - varies by instruction |
| Pixel ops comparison | O(p) - varies by sprite |
| Overall | O(n * (m + p)) where n = steps |

For zkVM, the prover cost is higher but verifier cost is polylogarithmic in n.

## Testing the Verifier

The verifier can detect:

1. **Corrupted traces** - Modified witness data
2. **Wrong ROM** - Verification with different program
3. **Wrong seed** - RNG state divergence
4. **Buggy emulator** - Implementation errors

Example test:
```rust
// Generate trace
let trace = Trace::generate(&mut vm, 100, seed)?;

// Verify (should succeed)
verify_trace(&rom, &trace)?;

// Corrupt trace
let mut bad_trace = trace.clone();
bad_trace.rows[50].witness.rng_byte = Some(0xFF);

// Verify (should fail)
assert!(verify_trace(&rom, &bad_trace).is_err());
```

## Usage

```rust
use chip8_stwo_vm::verify::verify_trace;

let trace = /* load or generate trace */;
let rom = /* load ROM bytes */;

match verify_trace(&rom, &trace) {
    Ok(()) => println!("Trace valid"),
    Err(e) => println!("Verification failed: {}", e),
}
```

From CLI:
```bash
cargo run --release -- run roms/demo.ch8 --steps 1000 --verify
```
