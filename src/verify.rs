//! Trace verifier.

use crate::chip8::{Chip8, Chip8Config, StepOutcome, StepWitness};
use crate::trace::{Trace, TraceRow};

fn apply_key_mask(vm: &mut Chip8, mask: u16) {
    for i in 0..16 {
        let pressed = ((mask >> i) & 1) == 1;
        vm.set_key(i as u8, pressed);
    }
}

fn compare_witness(expected: &StepWitness, got: &StepWitness, step: u64) -> Result<(), String> {
    if expected.key_mask != got.key_mask {
        return Err(format!("Step {step}: key_mask mismatch: expected 0x{:04X}, got 0x{:04X}", expected.key_mask, got.key_mask));
    }
    if expected.timer_tick != got.timer_tick {
        return Err(format!("Step {step}: timer_tick mismatch: expected {}, got {}", expected.timer_tick, got.timer_tick));
    }
    if expected.rng_byte != got.rng_byte {
        return Err(format!("Step {step}: rng_byte mismatch: expected {:?}, got {:?}", expected.rng_byte, got.rng_byte));
    }
    if expected.key_consumed != got.key_consumed {
        return Err(format!("Step {step}: key_consumed mismatch: expected {:?}, got {:?}", expected.key_consumed, got.key_consumed));
    }
    if expected.mem_ops != got.mem_ops {
        return Err(format!("Step {step}: mem_ops mismatch\nexpected: {:?}\n   got: {:?}", expected.mem_ops, got.mem_ops));
    }
    if expected.pixel_ops != got.pixel_ops {
        return Err(format!("Step {step}: pixel_ops mismatch\nexpected: {:?}\n   got: {:?}", expected.pixel_ops, got.pixel_ops));
    }
    Ok(())
}

fn compare_state(cfg: Chip8Config, row: &TraceRow, vm: &Chip8) -> Result<(), String> {
    if vm.state != row.state_before {
        return Err(format!(
            "Step {}: state_before mismatch\nexpected: {:?}\n   got: {:?}\n(cfg={cfg:?})",
            row.step, row.state_before, vm.state
        ));
    }
    if vm.rng_state() != row.rng_state_before {
        return Err(format!(
            "Step {}: rng_state_before mismatch: expected {}, got {}",
            row.step,
            row.rng_state_before,
            vm.rng_state()
        ));
    }
    // Also check opcode against ROM memory.
    let fetched = vm.mem.read_u16_be(vm.state.pc);
    if fetched != row.opcode {
        return Err(format!(
            "Step {}: opcode mismatch: trace has 0x{:04X}, memory has 0x{:04X} (pc=0x{:04X})",
            row.step,
            row.opcode,
            fetched,
            vm.state.pc
        ));
    }
    Ok(())
}

/// Replays `trace` against `rom` and checks that every recorded witness event matches.
///
/// This is a *native* verifier. In a real zkVM, this logic becomes AIR constraints.
pub fn verify_trace(rom: &[u8], trace: &Trace) -> Result<(), String> {
    let mut vm = Chip8::with_seed(trace.cfg, trace.seed);
    vm.load_rom(rom);
    vm.set_rng_state(trace.seed);

    for row in &trace.rows {
        apply_key_mask(&mut vm, row.witness.key_mask);

        compare_state(trace.cfg, row, &vm)?;

        let mut wit = StepWitness::default();
        let outcome = vm.step(row.witness.timer_tick, Some(&mut wit))?;

        if outcome != row.outcome {
            return Err(format!(
                "Step {}: outcome mismatch: expected {:?}, got {:?}",
                row.step, row.outcome, outcome
            ));
        }

        compare_witness(&row.witness, &wit, row.step)?;

        if outcome == StepOutcome::Halt {
            break;
        }
    }

    if vm.state != trace.final_state {
        return Err(format!(
            "Final state mismatch\nexpected: {:?}\n   got: {:?}",
            trace.final_state, vm.state
        ));
    }
    if vm.rng_state() != trace.final_rng_state {
        return Err(format!(
            "Final RNG state mismatch: expected {}, got {}",
            trace.final_rng_state,
            vm.rng_state()
        ));
    }

    Ok(())
}
