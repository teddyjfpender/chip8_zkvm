//! CHIP-8 interpreter core with SUPER-CHIP and XO-CHIP support.

use super::config::{Chip8Config, TimerTickPolicy};
use super::display::Display;
use super::instr::decode;
use super::memory::{Memory, FONT_START, LARGE_FONT_START};
use super::rng::XorShift32;
use super::state::Chip8State;
use super::witness::StepWitness;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepOutcome {
    /// The instruction executed normally.
    Continue,
    /// The VM is blocked on `Fx0A` (wait for key).
    WaitForKey,
    /// A halt instruction was encountered (0x0000 or 0x00FD).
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
    /// Flag registers for SUPER-CHIP (Fx75/Fx85) - 16 bytes of persistent storage
    flags: [u8; 16],
    /// For Fx0A: which key we're waiting to be released (None = waiting for press)
    wait_key_release: Option<u8>,
}

impl Chip8 {
    pub fn new(cfg: Chip8Config) -> Self {
        let mem = if cfg.xo_chip {
            let mut m = Memory::new_xochip();
            m.load_font_set();
            m.load_large_font_set();
            m
        } else {
            let mut m = Memory::default();
            m.load_font_set();
            m
        };
        Self {
            cfg,
            state: Chip8State::default(),
            mem,
            display: Display::default(),
            keys: [false; 16],
            rng: XorShift32::new(0xC0FFEE_u32),
            flags: [0; 16],
            wait_key_release: None,
        }
    }

    pub fn with_seed(cfg: Chip8Config, seed: u32) -> Self {
        let mut vm = Self::new(cfg);
        vm.rng = XorShift32::new(seed);
        vm
    }

    /// Create an XO-CHIP compatible VM.
    pub fn new_xochip() -> Self {
        Self::new(Chip8Config::xo_chip())
    }

    pub fn reset(&mut self) {
        self.state = Chip8State::default();
        self.display.clear_all();
        self.display.hires = false;
        self.display.active_planes = 1;
        self.keys = [false; 16];
        self.wait_key_release = None;
    }

    pub fn load_rom(&mut self, rom: &[u8]) {
        self.mem = if self.cfg.xo_chip {
            let mut m = Memory::new_xochip();
            m.load_font_set();
            m.load_large_font_set();
            m
        } else {
            let mut m = Memory::default();
            m.load_font_set();
            m
        };
        self.mem.load_rom(rom);
        self.reset();
    }

    pub fn set_key(&mut self, key: u8, pressed: bool) {
        let idx = (key & 0xF) as usize;
        self.keys[idx] = pressed;
    }

    pub fn is_key_pressed(&self, key: u8) -> bool {
        let idx = (key & 0xF) as usize;
        self.keys[idx]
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

        // Fetch opcode
        let hi = self.mem_read_u8(pc, witness.as_deref_mut());
        let lo = self.mem_read_u8(pc.wrapping_add(1), witness.as_deref_mut());
        let opcode = ((hi as u16) << 8) | (lo as u16);

        // Halt on 0x0000
        if opcode == 0x0000 {
            return Ok(StepOutcome::Halt);
        }

        let ins = decode(opcode);
        let x = ins.x as usize;
        let y = ins.y as usize;

        // By default, advance pc by 2
        let mut next_pc = pc.wrapping_add(2);

        match opcode {
            // === SUPER-CHIP / XO-CHIP special opcodes ===

            // 00CN: Scroll down N pixels (SUPER-CHIP)
            0x00C0..=0x00CF => {
                let n = (opcode & 0x000F) as usize;
                self.display.scroll_down(n);
            }

            // 00DN: Scroll up N pixels (XO-CHIP)
            0x00D0..=0x00DF if self.cfg.xo_chip => {
                let n = (opcode & 0x000F) as usize;
                self.display.scroll_up(n);
            }

            // 00E0: CLS
            0x00E0 => {
                self.display.clear();
            }

            // 00EE: RET
            0x00EE => {
                if self.state.sp == 0 {
                    return Err("Stack underflow on RET".to_string());
                }
                self.state.sp -= 1;
                let sp = self.state.sp as usize;
                next_pc = self.state.stack[sp];
            }

            // 00FB: Scroll right 4 pixels (SUPER-CHIP)
            0x00FB => {
                self.display.scroll_right(4);
            }

            // 00FC: Scroll left 4 pixels (SUPER-CHIP)
            0x00FC => {
                self.display.scroll_left(4);
            }

            // 00FD: Exit (SUPER-CHIP)
            0x00FD => {
                return Ok(StepOutcome::Halt);
            }

            // 00FE: Low resolution mode (SUPER-CHIP)
            0x00FE => {
                self.display.set_hires(false);
            }

            // 00FF: High resolution mode (SUPER-CHIP)
            0x00FF => {
                self.display.set_hires(true);
            }

            // Default 0x0XXX: SYS (ignored)
            _ if opcode & 0xF000 == 0x0000 => {
                // NOP
            }

            // 1nnn: JP addr
            _ if opcode & 0xF000 == 0x1000 => {
                next_pc = ins.nnn;
            }

            // 2nnn: CALL addr
            _ if opcode & 0xF000 == 0x2000 => {
                let sp = self.state.sp as usize;
                if sp >= 16 {
                    return Err("Stack overflow on CALL".to_string());
                }
                self.state.stack[sp] = pc.wrapping_add(2);
                self.state.sp += 1;
                next_pc = ins.nnn;
            }

            // 3xkk: SE Vx, byte
            _ if opcode & 0xF000 == 0x3000 => {
                if self.state.v[x] == ins.kk {
                    next_pc = pc.wrapping_add(4);
                }
            }

            // 4xkk: SNE Vx, byte
            _ if opcode & 0xF000 == 0x4000 => {
                if self.state.v[x] != ins.kk {
                    next_pc = pc.wrapping_add(4);
                }
            }

            // 5xy0: SE Vx, Vy
            _ if opcode & 0xF00F == 0x5000 => {
                if self.state.v[x] == self.state.v[y] {
                    next_pc = pc.wrapping_add(4);
                }
            }

            // 5xy2: Save Vx-Vy to memory (XO-CHIP)
            // When x <= y: ascending order (Vx at I+0, Vx+1 at I+1, ..., Vy at I+(y-x))
            // When x > y: descending order (Vx at I+0, Vx-1 at I+1, ..., Vy at I+(x-y))
            _ if opcode & 0xF00F == 0x5002 && self.cfg.xo_chip => {
                if x <= y {
                    for (offset, reg) in (x..=y).enumerate() {
                        self.mem_write_u8(self.state.i.wrapping_add(offset as u16), self.state.v[reg], witness.as_deref_mut());
                    }
                } else {
                    for (offset, reg) in (y..=x).rev().enumerate() {
                        self.mem_write_u8(self.state.i.wrapping_add(offset as u16), self.state.v[reg], witness.as_deref_mut());
                    }
                }
            }

            // 5xy3: Load Vx-Vy from memory (XO-CHIP)
            // When x <= y: ascending order (Vx from I+0, Vx+1 from I+1, ..., Vy from I+(y-x))
            // When x > y: descending order (Vx from I+0, Vx-1 from I+1, ..., Vy from I+(x-y))
            _ if opcode & 0xF00F == 0x5003 && self.cfg.xo_chip => {
                if x <= y {
                    for (offset, reg) in (x..=y).enumerate() {
                        self.state.v[reg] = self.mem_read_u8(self.state.i.wrapping_add(offset as u16), witness.as_deref_mut());
                    }
                } else {
                    for (offset, reg) in (y..=x).rev().enumerate() {
                        self.state.v[reg] = self.mem_read_u8(self.state.i.wrapping_add(offset as u16), witness.as_deref_mut());
                    }
                }
            }

            // 6xkk: LD Vx, byte
            _ if opcode & 0xF000 == 0x6000 => {
                self.state.v[x] = ins.kk;
            }

            // 7xkk: ADD Vx, byte
            _ if opcode & 0xF000 == 0x7000 => {
                self.state.v[x] = self.state.v[x].wrapping_add(ins.kk);
            }

            // 8xy0: LD Vx, Vy
            _ if opcode & 0xF00F == 0x8000 => {
                self.state.v[x] = self.state.v[y];
            }

            // 8xy1: OR Vx, Vy
            _ if opcode & 0xF00F == 0x8001 => {
                self.state.v[x] |= self.state.v[y];
            }

            // 8xy2: AND Vx, Vy
            _ if opcode & 0xF00F == 0x8002 => {
                self.state.v[x] &= self.state.v[y];
            }

            // 8xy3: XOR Vx, Vy
            _ if opcode & 0xF00F == 0x8003 => {
                self.state.v[x] ^= self.state.v[y];
            }

            // 8xy4: ADD Vx, Vy
            _ if opcode & 0xF00F == 0x8004 => {
                let (res, carry) = self.state.v[x].overflowing_add(self.state.v[y]);
                self.state.v[x] = res;
                self.state.v[0xF] = if carry { 1 } else { 0 };
            }

            // 8xy5: SUB Vx, Vy
            _ if opcode & 0xF00F == 0x8005 => {
                let (res, borrow) = self.state.v[x].overflowing_sub(self.state.v[y]);
                self.state.v[x] = res;
                self.state.v[0xF] = if borrow { 0 } else { 1 };
            }

            // 8xy6: SHR Vx {, Vy}
            _ if opcode & 0xF00F == 0x8006 => {
                let src = if self.cfg.shift_uses_vy { self.state.v[y] } else { self.state.v[x] };
                self.state.v[0xF] = src & 1;
                self.state.v[x] = src >> 1;
            }

            // 8xy7: SUBN Vx, Vy
            _ if opcode & 0xF00F == 0x8007 => {
                let (res, borrow) = self.state.v[y].overflowing_sub(self.state.v[x]);
                self.state.v[x] = res;
                self.state.v[0xF] = if borrow { 0 } else { 1 };
            }

            // 8xyE: SHL Vx {, Vy}
            _ if opcode & 0xF00F == 0x800E => {
                let src = if self.cfg.shift_uses_vy { self.state.v[y] } else { self.state.v[x] };
                self.state.v[0xF] = (src >> 7) & 1;
                self.state.v[x] = src << 1;
            }

            // 9xy0: SNE Vx, Vy
            _ if opcode & 0xF00F == 0x9000 => {
                if self.state.v[x] != self.state.v[y] {
                    next_pc = pc.wrapping_add(4);
                }
            }

            // Annn: LD I, addr
            _ if opcode & 0xF000 == 0xA000 => {
                self.state.i = ins.nnn;
            }

            // Bnnn: JP V0, addr
            _ if opcode & 0xF000 == 0xB000 => {
                next_pc = ins.nnn.wrapping_add(self.state.v[0] as u16);
            }

            // Cxkk: RND Vx, byte
            _ if opcode & 0xF000 == 0xC000 => {
                let r = self.rng.next_u8();
                if let Some(w) = witness.as_deref_mut() {
                    w.rng_byte = Some(r);
                }
                self.state.v[x] = r & ins.kk;
            }

            // Dxyn: DRW Vx, Vy, nibble
            _ if opcode & 0xF000 == 0xD000 => {
                let vx = self.state.v[x];
                let vy = self.state.v[y];
                let n = ins.n as usize;
                let _planes = self.display.active_planes; // For debug

                if n == 0 {
                    // SUPER-CHIP/XO-CHIP: 16x16 sprite
                    // In XO-CHIP with both planes active, read 64 bytes (32 per plane)
                    let both_planes = self.cfg.xo_chip && self.display.active_planes == 3;
                    let total_bytes = if both_planes { 64 } else { 32 };

                    let mut sprite = Vec::with_capacity(total_bytes);
                    for row in 0..total_bytes {
                        let addr = self.state.i.wrapping_add(row as u16);
                        let b = self.mem_read_u8(addr, witness.as_deref_mut());
                        sprite.push(b);
                    }
                    let mut toggled = Vec::new();
                    let collision = if both_planes {
                        self.display.draw_sprite_16x16_xochip(vx, vy, &sprite, &mut toggled)
                    } else {
                        self.display.draw_sprite_16x16(vx, vy, &sprite, &mut toggled)
                    };
                    if let Some(w) = witness.as_deref_mut() {
                        for (px, py) in toggled {
                            w.record_pixel(px, py);
                        }
                    }
                    self.state.v[0xF] = if collision { 1 } else { 0 };
                } else {
                    // Standard sprite (n=1-15)
                    // For XO-CHIP: the SAME sprite data is drawn to ALL active planes
                    // (split/planar format is ONLY for 16x16 sprites)
                    let mut sprite = Vec::with_capacity(n);
                    for row in 0..n {
                        let addr = self.state.i.wrapping_add(row as u16);
                        let b = self.mem_read_u8(addr, witness.as_deref_mut());
                        sprite.push(b);
                    }

                    let mut toggled = Vec::new();
                    // draw_sprite already handles drawing to all active planes
                    let collision = self.display.draw_sprite(vx, vy, &sprite, &mut toggled);

                    if let Some(w) = witness.as_deref_mut() {
                        for (px, py) in toggled {
                            w.record_pixel(px, py);
                        }
                    }
                    self.state.v[0xF] = if collision { 1 } else { 0 };
                }
            }

            // Ex9E: SKP Vx
            _ if opcode & 0xF0FF == 0xE09E => {
                let key = (self.state.v[x] & 0xF) as usize;
                if self.keys[key] {
                    next_pc = pc.wrapping_add(4);
                }
            }

            // ExA1: SKNP Vx
            _ if opcode & 0xF0FF == 0xE0A1 => {
                let key = (self.state.v[x] & 0xF) as usize;
                if !self.keys[key] {
                    next_pc = pc.wrapping_add(4);
                }
            }

            // F000: i := long NNNN (XO-CHIP) - read next word as 16-bit address
            0xF000 if self.cfg.xo_chip => {
                let addr_hi = self.mem_read_u8(pc.wrapping_add(2), witness.as_deref_mut());
                let addr_lo = self.mem_read_u8(pc.wrapping_add(3), witness.as_deref_mut());
                self.state.i = ((addr_hi as u16) << 8) | (addr_lo as u16);
                next_pc = pc.wrapping_add(4); // Skip 4 bytes (opcode + address)
            }

            // FN01: plane N (XO-CHIP)
            _ if opcode & 0xF0FF == 0xF001 && self.cfg.xo_chip => {
                let n = ((opcode >> 8) & 0x0F) as u8;
                self.display.set_plane(n);
            }

            // F002: audio (XO-CHIP) - load 16 bytes to audio pattern buffer
            // We don't implement audio, just skip the data
            0xF002 if self.cfg.xo_chip => {
                // Read 16 bytes from memory at I (for witness)
                for offset in 0..16u16 {
                    self.mem_read_u8(self.state.i.wrapping_add(offset), witness.as_deref_mut());
                }
            }

            // Fx07: LD Vx, DT
            _ if opcode & 0xF0FF == 0xF007 => {
                self.state.v[x] = self.state.dt;
            }

            // Fx0A: LD Vx, K (wait for key press AND release)
            // Original COSMAC VIP behavior: wait for press, store key, wait for release
            _ if opcode & 0xF0FF == 0xF00A => {
                if let Some(key) = self.wait_key_release {
                    // Phase 2: We've detected a key press, now waiting for release
                    if !self.keys[key as usize] {
                        // Key released - we can continue
                        self.wait_key_release = None;
                        // v[x] was already set in phase 1
                    } else {
                        // Still waiting for release
                        next_pc = pc;
                    }
                } else {
                    // Phase 1: Waiting for any key to be pressed
                    if let Some((idx, _)) = self.keys.iter().enumerate().find(|(_, &p)| p) {
                        self.state.v[x] = idx as u8;
                        self.wait_key_release = Some(idx as u8);
                        if let Some(w) = witness.as_deref_mut() {
                            w.key_consumed = Some(idx as u8);
                        }
                        // Stay on this instruction to wait for release
                        next_pc = pc;
                    } else {
                        // No key pressed, keep waiting
                        next_pc = pc;
                    }
                }
            }

            // Fx15: LD DT, Vx
            _ if opcode & 0xF0FF == 0xF015 => {
                self.state.dt = self.state.v[x];
            }

            // Fx18: LD ST, Vx
            _ if opcode & 0xF0FF == 0xF018 => {
                self.state.st = self.state.v[x];
            }

            // Fx1E: ADD I, Vx
            _ if opcode & 0xF0FF == 0xF01E => {
                let vx = self.state.v[x] as u16;
                if self.cfg.set_vf_on_i_overflow {
                    let sum = self.state.i as u32 + vx as u32;
                    self.state.v[0xF] = if sum > 0x0FFF { 1 } else { 0 };
                }
                self.state.i = self.state.i.wrapping_add(vx);
            }

            // Fx29: LD F, Vx (small 5-byte font)
            _ if opcode & 0xF0FF == 0xF029 => {
                let vx = (self.state.v[x] & 0xF) as u16;
                self.state.i = FONT_START + vx * 5;
            }

            // Fx30: LD HF, Vx (large 10-byte font, SUPER-CHIP)
            _ if opcode & 0xF0FF == 0xF030 => {
                let vx = (self.state.v[x] & 0xF) as u16;
                self.state.i = LARGE_FONT_START + vx * 10;
            }

            // Fx33: LD B, Vx
            _ if opcode & 0xF0FF == 0xF033 => {
                let vx = self.state.v[x];
                let hundreds = vx / 100;
                let tens = (vx / 10) % 10;
                let ones = vx % 10;
                let i = self.state.i;
                self.mem_write_u8(i, hundreds, witness.as_deref_mut());
                self.mem_write_u8(i.wrapping_add(1), tens, witness.as_deref_mut());
                self.mem_write_u8(i.wrapping_add(2), ones, witness.as_deref_mut());
            }

            // Fx3A: pitch := Vx (XO-CHIP audio pitch)
            _ if opcode & 0xF0FF == 0xF03A && self.cfg.xo_chip => {
                // Audio pitch - we don't implement audio, just accept the instruction
            }

            // Fx55: LD [I], V0..Vx
            _ if opcode & 0xF0FF == 0xF055 => {
                let i = self.state.i;
                for idx in 0..=ins.x as u16 {
                    let val = self.state.v[idx as usize];
                    self.mem_write_u8(i.wrapping_add(idx), val, witness.as_deref_mut());
                }
                if self.cfg.load_store_increments_i {
                    self.state.i = self.state.i.wrapping_add(ins.x as u16 + 1);
                }
            }

            // Fx65: LD V0..Vx, [I]
            _ if opcode & 0xF0FF == 0xF065 => {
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

            // Fx75: Save V0-Vx to flag registers (SUPER-CHIP/XO-CHIP)
            _ if opcode & 0xF0FF == 0xF075 => {
                for idx in 0..=ins.x.min(15) {
                    self.flags[idx as usize] = self.state.v[idx as usize];
                }
            }

            // Fx85: Load V0-Vx from flag registers (SUPER-CHIP/XO-CHIP)
            _ if opcode & 0xF0FF == 0xF085 => {
                for idx in 0..=ins.x.min(15) {
                    self.state.v[idx as usize] = self.flags[idx as usize];
                }
            }

            _ => {
                return Err(format!("Unknown opcode 0x{opcode:04X} at PC=0x{pc:04X}"));
            }
        }

        // Update pc
        self.state.pc = next_pc;

        // Timer tick
        let do_tick = match self.cfg.timer_tick_policy {
            TimerTickPolicy::Explicit => timer_tick,
            TimerTickPolicy::EveryInstruction => true,
        };
        if do_tick {
            self.tick_timers();
        }

        // Check for wait-for-key blocking
        if opcode & 0xF0FF == 0xF00A && self.state.pc == pc {
            return Ok(StepOutcome::WaitForKey);
        }

        Ok(StepOutcome::Continue)
    }

    /// Convenience: run up to `max_steps` (or until Halt).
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
