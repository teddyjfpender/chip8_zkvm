//! Simple deterministic RNG used for `Cxkk`.

/// A small xorshift32 RNG (deterministic, fast, not crypto).
#[derive(Clone, Copy, Debug)]
pub struct XorShift32 {
    state: u32,
}

impl XorShift32 {
    pub fn new(seed: u32) -> Self {
        // Avoid the all-zero state.
        let seed = if seed == 0 { 0xDEADBEEF } else { seed };
        Self { state: seed }
    }

    pub fn state(&self) -> u32 {
        self.state
    }

    pub fn set_state(&mut self, state: u32) {
        self.state = if state == 0 { 0xDEADBEEF } else { state };
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    pub fn next_u8(&mut self) -> u8 {
        (self.next_u32() & 0xFF) as u8
    }
}
