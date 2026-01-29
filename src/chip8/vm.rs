//! CHIP-8 interpreter core.

use super::config::{Chip8Config, TimerTickPolicy};
use super::display::Display;
use super::instr::decode;
use super::memory::{Memory, FONT_START, PROGRAM_START};
use super::rng::XorShift32;
use super::state::Chip8State;
use super::witness::StepWitness;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepOutcome {
    /// The instruction executed normally.
    Continue,
    /// The VM is blocked on `Fx0A` (wait for key).
    WaitForKey,
    /// A non-standard `0x0000` instruction was encountered.
    Halt,
}

#[derive(Clone, Debug)]
pub struct Chip8 {
    pub cfg: Chip8Config,
    pub state: Chip8State,
    pub mem: Memory,
    pub display: Display,
    keys: [bool; 16],
    rng: XorShift32,
}

impl Chip8 {
    pub fn new(cfg: Chip8Config) -> Self {
        let mut mem = Memory::default();
        mem.load_font_set();
        Self {
            cfg,
            state: Chip8State::default(),
            mem,
            display: Display::default(),
            keys: [false; 16],
            rng: XorShift32::new(0xC0FFEE_u32),
        }
    }

    pub fn with_seed(cfg: Chip8Config, seed: u32) -> Self {
        let mut vm = Self::new(cfg);
        vm.rng = XorShift32::new(seed);
        vm
    }

    pub fn reset(&mut self) {
        self.state = Chip8State::default();
        self.display.clear();
        self.keys = [false; 16];
        // memory intentionally not cleared here.
    }

    pub fn load_rom(&mut self, rom: &[u8]) {
        self.mem = Memory::default();
        self.mem.load_font_set();
        self.mem.load_rom(rom);
        self.reset();
    }

    pub fn set_key(&mut self, key: u8, pressed: bool) {
        let idx = (key & 0xF) as usize;
        self.keys[idx] = pressed;
    }

    pub fn key_mask(&self) -> u16 {
        let mut mask = 0u16;
        for (i, &p) in self.keys.iter().enumerate() {
            if p {
                mask |= 1u16 << i;
            }
        }
        mask
    }

    pub fn rng_state(&self) -> u32 {
        self.rng.state()
    }

    pub fn set_rng_state(&mut self, state: u32) {
        self.rng.set_state(state);
    }

    fn mem_read_u8(&self, addr: u16, wit: Option<&mut StepWitness>) -> u8 {
        let v = self.mem.read_u8(addr);
        if let Some(w) = wit {
            w.record_read(addr, v);
        }
        v
    }

    fn mem_write_u8(&mut self, addr: u16, value: u8, wit: Option<&mut StepWitness>) {
        self.mem.write_u8(addr, value);
        if let Some(w) = wit {
            w.record_write(addr, value);
        }
    }

    fn tick_timers(&mut self) {
        if self.state.dt > 0 {
            self.state.dt -= 1;
        }
        if self.state.st > 0 {
            self.state.st -= 1;
        }
    }

    /// Executes a single instruction.
    ///
    /// * `timer_tick` is only used if `cfg.timer_tick_policy == Explicit`.
    pub fn step(&mut self, timer_tick: bool, mut witness: Option<&mut StepWitness>) -> Result<StepOutcome, String> {
        if let Some(w) = witness.as_deref_mut() {
            w.clear();
            w.key_mask = self.key_mask();
            w.timer_tick = match self.cfg.timer_tick_policy {
                TimerTickPolicy::Explicit => timer_tick,
                TimerTickPolicy::EveryInstruction => true,
            };
        }

        let pc = self.state.pc;

        // Fetch opcode and log the two memory reads.
        let hi = self.mem_read_u8(pc, witness.as_deref_mut());
        let lo = self.mem_read_u8(pc.wrapping_add(1), witness.as_deref_mut());
        let opcode = ((hi as u16) << 8) | (lo as u16);

        if opcode == 0x0000 {
            return Ok(StepOutcome::Halt);
        }

        let ins = decode(opcode);
        let x = ins.x as usize;
        let y = ins.y as usize;

        // By default, advance pc by 2.
        let mut next_pc = pc.wrapping_add(2);

        match (ins.n1, ins.x, ins.y, ins.n, ins.kk, ins.nnn) {
            (0x0, 0x0, 0xE, 0x0, _, _) => {
                // 00E0: CLS
                self.display.clear();
            }
            (0x0, 0x0, 0xE, 0xE, _, _) => {
                // 00EE: RET
                if self.state.sp == 0 {
                    return Err("Stack underflow on RET".to_string());
                }
                self.state.sp -= 1;
                let sp = self.state.sp as usize;
                next_pc = self.state.stack[sp];
            }
            (0x0, _, _, _, _, _) => {
                // 0nnn: SYS (ignored)
                // Historically jumps to RCA 1802 routine. Modern interpreters treat as NOP.
            }
            (0x1, _, _, _, _, addr) => {
                // 1nnn: JP addr
                next_pc = addr;
            }
            (0x2, _, _, _, _, addr) => {
                // 2nnn: CALL addr
                let sp = self.state.sp as usize;
                if sp >= 16 {
                    return Err("Stack overflow on CALL".to_string());
                }
                self.state.stack[sp] = pc.wrapping_add(2);
                self.state.sp += 1;
                next_pc = addr;
            }
            (0x3, _, _, _, kk, _) => {
                // 3xkk: SE Vx, byte
                if self.state.v[x] == kk {
                    next_pc = pc.wrapping_add(4);
                }
            }
            (0x4, _, _, _, kk, _) => {
                // 4xkk: SNE Vx, byte
                if self.state.v[x] != kk {
                    next_pc = pc.wrapping_add(4);
                }
            }
            (0x5, _, _, 0x0, _, _) => {
                // 5xy0: SE Vx, Vy
                if self.state.v[x] == self.state.v[y] {
                    next_pc = pc.wrapping_add(4);
                }
            }
            (0x6, _, _, _, kk, _) => {
                // 6xkk: LD Vx, byte
                self.state.v[x] = kk;
            }
            (0x7, _, _, _, kk, _) => {
                // 7xkk: ADD Vx, byte
                self.state.v[x] = self.state.v[x].wrapping_add(kk);
            }
            (0x8, _, _, 0x0, _, _) => {
                // 8xy0: LD Vx, Vy
                self.state.v[x] = self.state.v[y];
            }
            (0x8, _, _, 0x1, _, _) => {
                // 8xy1: OR Vx, Vy
                self.state.v[x] |= self.state.v[y];
            }
            (0x8, _, _, 0x2, _, _) => {
                // 8xy2: AND Vx, Vy
                self.state.v[x] &= self.state.v[y];
            }
            (0x8, _, _, 0x3, _, _) => {
                // 8xy3: XOR Vx, Vy
                self.state.v[x] ^= self.state.v[y];
            }
            (0x8, _, _, 0x4, _, _) => {
                // 8xy4: ADD Vx, Vy
                let (res, carry) = self.state.v[x].overflowing_add(self.state.v[y]);
                self.state.v[x] = res;
                self.state.v[0xF] = if carry { 1 } else { 0 };
            }
            (0x8, _, _, 0x5, _, _) => {
                // 8xy5: SUB Vx, Vy
                let (res, borrow) = self.state.v[x].overflowing_sub(self.state.v[y]);
                self.state.v[x] = res;
                self.state.v[0xF] = if borrow { 0 } else { 1 };
            }
            (0x8, _, _, 0x6, _, _) => {
                // 8xy6: SHR Vx {, Vy}
                let src = if self.cfg.shift_uses_vy { self.state.v[y] } else { self.state.v[x] };
                self.state.v[0xF] = src & 1;
                self.state.v[x] = src >> 1;
            }
            (0x8, _, _, 0x7, _, _) => {
                // 8xy7: SUBN Vx, Vy
                let (res, borrow) = self.state.v[y].overflowing_sub(self.state.v[x]);
                self.state.v[x] = res;
                self.state.v[0xF] = if borrow { 0 } else { 1 };
            }
            (0x8, _, _, 0xE, _, _) => {
                // 8xyE: SHL Vx {, Vy}
                let src = if self.cfg.shift_uses_vy { self.state.v[y] } else { self.state.v[x] };
                self.state.v[0xF] = (src >> 7) & 1;
                self.state.v[x] = src << 1;
            }
            (0x9, _, _, 0x0, _, _) => {
                // 9xy0: SNE Vx, Vy
                if self.state.v[x] != self.state.v[y] {
                    next_pc = pc.wrapping_add(4);
                }
            }
            (0xA, _, _, _, _, addr) => {
                // Annn: LD I, addr
                self.state.i = addr;
            }
            (0xB, _, _, _, _, addr) => {
                // Bnnn: JP V0, addr
                next_pc = addr.wrapping_add(self.state.v[0] as u16);
            }
            (0xC, _, _, _, kk, _) => {
                // Cxkk: RND Vx, byte
                let r = self.rng.next_u8();
                if let Some(w) = witness.as_deref_mut() {
                    w.rng_byte = Some(r);
                }
                self.state.v[x] = r & kk;
            }
            (0xD, _, _, n, _, _) => {
                // Dxyn: DRW Vx, Vy, nibble
                let vx = self.state.v[x];
                let vy = self.state.v[y];
                let height = n as usize;
                let mut sprite = Vec::with_capacity(height);
                for row in 0..height {
                    let addr = self.state.i.wrapping_add(row as u16);
                    let b = self.mem_read_u8(addr, witness.as_deref_mut());
                    sprite.push(b);
                }
                let mut toggled = Vec::new();
                let collision = self.display.draw_sprite(vx, vy, &sprite, &mut toggled);
                if let Some(w) = witness.as_deref_mut() {
                    for (px, py) in toggled {
                        w.record_pixel(px, py);
                    }
                }
                self.state.v[0xF] = if collision { 1 } else { 0 };
            }
            (0xE, _, 0x9, 0xE, _, _) => {
                // Ex9E: SKP Vx
                let key = (self.state.v[x] & 0xF) as usize;
                if self.keys[key] {
                    next_pc = pc.wrapping_add(4);
                }
            }
            (0xE, _, 0xA, 0x1, _, _) => {
                // ExA1: SKNP Vx
                let key = (self.state.v[x] & 0xF) as usize;
                if !self.keys[key] {
                    next_pc = pc.wrapping_add(4);
                }
            }
            (0xF, _, 0x0, 0x7, _, _) => {
                // Fx07: LD Vx, DT
                self.state.v[x] = self.state.dt;
            }
            (0xF, _, 0x0, 0xA, _, _) => {
                // Fx0A: LD Vx, K (wait for key)
                if let Some((idx, _)) = self.keys.iter().enumerate().find(|(_, &p)| p) {
                    self.state.v[x] = idx as u8;
                    if let Some(w) = witness.as_deref_mut() {
                        w.key_consumed = Some(idx as u8);
                    }
                } else {
                    // Block: do not advance pc.
                    next_pc = pc;
                }
            }
            (0xF, _, 0x1, 0x5, _, _) => {
                // Fx15: LD DT, Vx
                self.state.dt = self.state.v[x];
            }
            (0xF, _, 0x1, 0x8, _, _) => {
                // Fx18: LD ST, Vx
                self.state.st = self.state.v[x];
            }
            (0xF, _, 0x1, 0xE, _, _) => {
                // Fx1E: ADD I, Vx
                let vx = self.state.v[x] as u16;
                if self.cfg.set_vf_on_i_overflow {
                    // Some interpreters set VF if I overflows beyond 0x0FFF.
                    let sum = self.state.i as u32 + vx as u32;
                    self.state.v[0xF] = if sum > 0x0FFF { 1 } else { 0 };
                }
                self.state.i = self.state.i.wrapping_add(vx);
            }
            (0xF, _, 0x2, 0x9, _, _) => {
                // Fx29: LD F, Vx
                let vx = (self.state.v[x] & 0xF) as u16;
                self.state.i = FONT_START + vx * 5;
            }
            (0xF, _, 0x3, 0x3, _, _) => {
                // Fx33: LD B, Vx
                let vx = self.state.v[x];
                let hundreds = vx / 100;
                let tens = (vx / 10) % 10;
                let ones = vx % 10;
                let i = self.state.i;
                self.mem_write_u8(i, hundreds, witness.as_deref_mut());
                self.mem_write_u8(i.wrapping_add(1), tens, witness.as_deref_mut());
                self.mem_write_u8(i.wrapping_add(2), ones, witness.as_deref_mut());
            }
            (0xF, _, 0x5, 0x5, _, _) => {
                // Fx55: LD [I], V0..Vx
                let i = self.state.i;
                for idx in 0..=ins.x as u16 {
                    let val = self.state.v[idx as usize];
                    self.mem_write_u8(i.wrapping_add(idx), val, witness.as_deref_mut());
                }
                if self.cfg.load_store_increments_i {
                    self.state.i = self.state.i.wrapping_add(ins.x as u16 + 1);
                }
            }
            (0xF, _, 0x6, 0x5, _, _) => {
                // Fx65: LD V0..Vx, [I]
                let i = self.state.i;
                for idx in 0..=ins.x as u16 {
                    let addr = i.wrapping_add(idx);
                    let val = self.mem_read_u8(addr, witness.as_deref_mut());
                    self.state.v[idx as usize] = val;
                }
                if self.cfg.load_store_increments_i {
                    self.state.i = self.state.i.wrapping_add(ins.x as u16 + 1);
                }
            }
            _ => {
                return Err(format!("Unknown or unimplemented opcode 0x{opcode:04X} at PC=0x{pc:04X}"));
            }
        }

        // Update pc.
        self.state.pc = next_pc;

        // Timer tick.
        let do_tick = match self.cfg.timer_tick_policy {
            TimerTickPolicy::Explicit => timer_tick,
            TimerTickPolicy::EveryInstruction => true,
        };
        if do_tick {
            self.tick_timers();
        }

        // Determine outcome.
        // (Fx0A blocks by leaving pc unchanged.)
        if opcode & 0xF0FF == 0xF00A && self.state.pc == pc {
            return Ok(StepOutcome::WaitForKey);
        }

        Ok(StepOutcome::Continue)
    }

    /// Convenience: run up to `max_steps` (or until Halt) and return the number of executed steps.
    pub fn run(&mut self, max_steps: usize) -> Result<usize, String> {
        for step in 0..max_steps {
            match self.step(false, None)? {
                StepOutcome::Continue | StepOutcome::WaitForKey => {}
                StepOutcome::Halt => return Ok(step),
            }
        }
        Ok(max_steps)
    }
}
