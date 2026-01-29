//! Witness / trace events for a single executed instruction.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemOpKind {
    Read,
    Write,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemOp {
    pub kind: MemOpKind,
    pub addr: u16,
    pub value: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PixelOp {
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Debug, Default)]
pub struct StepWitness {
    pub mem_ops: Vec<MemOp>,
    pub pixel_ops: Vec<PixelOp>,
    /// Random byte used by `Cxkk` if that instruction was executed.
    pub rng_byte: Option<u8>,
    /// Keyboard state at start of step, as a 16-bit mask.
    pub key_mask: u16,
    /// Key index consumed by `Fx0A` (wait-for-key) if the instruction completed.
    pub key_consumed: Option<u8>,
    /// Whether a timer tick was applied during this step.
    pub timer_tick: bool,
}

impl StepWitness {
    pub fn clear(&mut self) {
        self.mem_ops.clear();
        self.pixel_ops.clear();
        self.rng_byte = None;
        self.key_mask = 0;
        self.key_consumed = None;
        self.timer_tick = false;
    }

    #[inline]
    pub fn record_read(&mut self, addr: u16, value: u8) {
        self.mem_ops.push(MemOp { kind: MemOpKind::Read, addr, value });
    }

    #[inline]
    pub fn record_write(&mut self, addr: u16, value: u8) {
        self.mem_ops.push(MemOp { kind: MemOpKind::Write, addr, value });
    }

    #[inline]
    pub fn record_pixel(&mut self, x: u8, y: u8) {
        self.pixel_ops.push(PixelOp { x, y });
    }
}
