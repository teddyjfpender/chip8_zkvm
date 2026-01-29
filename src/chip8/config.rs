//! Compatibility / quirk flags.

/// How the delay/sound timers are updated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimerTickPolicy {
    /// The caller supplies whether a 60Hz tick occurred for the current step.
    /// (This is useful for zkVM style traces where time is an explicit witness.)
    Explicit,
    /// Decrement timers on every executed instruction (not accurate, but simple).
    EveryInstruction,
}

/// CHIP-8 interpreter compatibility flags.
#[derive(Clone, Copy, Debug)]
pub struct Chip8Config {
    /// If true, 8xy6 and 8xyE use Vy as the source (legacy quirk).
    /// If false, they use Vx (common modern behaviour).
    pub shift_uses_vy: bool,

    /// If true, Fx55 and Fx65 increment I by x+1 (original CHIP-8 behaviour).
    /// If false, I is left unchanged (common modern behaviour).
    pub load_store_increments_i: bool,

    /// If true, Fx1E sets VF on 12-bit overflow of I (some interpreters).
    /// If false, VF is left unchanged.
    pub set_vf_on_i_overflow: bool,

    /// Timer tick policy.
    pub timer_tick_policy: TimerTickPolicy,
}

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
