//! Execution trace (witness) format.

use crate::chip8::{Chip8, Chip8Config, Chip8State, StepOutcome, StepWitness};

/// A recorded key event during interactive gameplay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// The step number when this event occurred.
    pub step: u64,
    /// The key (0-F).
    pub key: u8,
    /// True = pressed, false = released.
    pub pressed: bool,
}

/// Recorded input session from interactive gameplay.
#[derive(Clone, Debug, Default)]
pub struct InputRecording {
    /// Key events in chronological order.
    pub events: Vec<KeyEvent>,
}

impl InputRecording {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    /// Record a key press or release at a given step.
    pub fn record(&mut self, step: u64, key: u8, pressed: bool) {
        self.events.push(KeyEvent { step, key, pressed });
    }

    /// Get all key events that should be applied at this step.
    pub fn events_at_step(&self, step: u64) -> impl Iterator<Item = &KeyEvent> {
        self.events.iter().filter(move |e| e.step == step)
    }
}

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
    /// Generate trace without any key inputs (for non-interactive ROMs).
    pub fn generate(vm: &mut Chip8, max_steps: usize, seed: u32) -> Result<Self, String> {
        Self::generate_with_inputs(vm, max_steps, seed, &InputRecording::default())
    }

    /// Generate trace replaying recorded key inputs.
    pub fn generate_with_inputs(
        vm: &mut Chip8,
        max_steps: usize,
        seed: u32,
        inputs: &InputRecording,
    ) -> Result<Self, String> {
        // Ensure VM RNG is in a known state.
        vm.set_rng_state(seed);
        let cfg = vm.cfg;

        // Pre-index events by step for efficient lookup
        let mut events_by_step: std::collections::HashMap<u64, Vec<&KeyEvent>> =
            std::collections::HashMap::new();
        for event in &inputs.events {
            events_by_step.entry(event.step).or_default().push(event);
        }

        let mut rows = Vec::with_capacity(max_steps);
        for step in 0..max_steps {
            // Apply any key events for this step
            if let Some(events) = events_by_step.get(&(step as u64)) {
                for event in events {
                    vm.set_key(event.key, event.pressed);
                }
            }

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
