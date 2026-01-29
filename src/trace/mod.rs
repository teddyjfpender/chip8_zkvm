//! Execution trace (witness) format.

use crate::chip8::{Chip8, Chip8Config, Chip8State, StepOutcome, StepWitness};

#[derive(Clone, Debug)]
pub struct TraceRow {
    pub step: u64,
    pub opcode: u16,
    pub state_before: Chip8State,
    pub rng_state_before: u32,
    pub witness: StepWitness,
    pub outcome: StepOutcome,
}

#[derive(Clone, Debug)]
pub struct Trace {
    pub cfg: Chip8Config,
    pub seed: u32,
    pub rows: Vec<TraceRow>,
    pub final_state: Chip8State,
    pub final_rng_state: u32,
}

impl Trace {
    pub fn generate(vm: &mut Chip8, max_steps: usize, seed: u32) -> Result<Self, String> {
        // Ensure VM RNG is in a known state.
        vm.set_rng_state(seed);
        let cfg = vm.cfg;

        let mut rows = Vec::with_capacity(max_steps);
        for step in 0..max_steps {
            let state_before = vm.state.clone();
            let rng_state_before = vm.rng_state();
            let opcode = vm.mem.read_u16_be(state_before.pc);

            let mut witness = StepWitness::default();
            let outcome = vm.step(false, Some(&mut witness))?;

            rows.push(TraceRow {
                step: step as u64,
                opcode,
                state_before,
                rng_state_before,
                witness,
                outcome,
            });

            if outcome == StepOutcome::Halt {
                break;
            }
        }

        let final_state = vm.state.clone();
        let final_rng_state = vm.rng_state();
        Ok(Self { cfg, seed, rows, final_state, final_rng_state })
    }
}
