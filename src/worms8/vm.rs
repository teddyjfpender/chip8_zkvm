//! WORMS-8 Virtual Machine - CPU and instruction execution.
//!
//! The WORMS-8 VM is an extended CHIP-8 interpreter that adds features
//! specifically designed for Worms-style artillery games.
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────┐
//! │                    WORMS-8 VM                           │
//! ├──────────────┬──────────────┬──────────────────────────┤
//! │    CPU       │    Memory    │        Display           │
//! │  (State)     │   (128KB)    │     (320×200×8)          │
//! │              │              │                          │
//! │ V0-VF (8b)   │ ROM @0x200   │  Palette (256 colors)    │
//! │ X0-X3 (16b)  │ RAM @0x1000  │  Pixel buffer            │
//! │ ACC   (16b)  │ VRAM @0x10000│  Drawing primitives      │
//! │ I     (32b)  │              │                          │
//! │ PC    (32b)  │              │                          │
//! │ SP    (8b)   │              │                          │
//! │ Stack [16]   │              │                          │
//! │ DT, ST (8b)  │              │                          │
//! │ FLAGS        │              │                          │
//! └──────────────┴──────────────┴──────────────────────────┘
//! ```
//!
//! # Instruction Cycle
//!
//! Each `step()` call:
//! 1. Fetches 2 bytes from memory at PC
//! 2. Decodes the opcode
//! 3. For extended opcodes (F0XX): fetches 2 more bytes for parameters
//! 4. Executes the instruction
//! 5. Updates PC (typically +2, or +4 for extended)
//! 6. Optionally ticks timers (DT, ST)
//!
//! # Compatibility
//!
//! WORMS-8 is backwards-compatible with standard CHIP-8 programs:
//!
//! - All standard opcodes work as expected
//! - DRW uses XOR but with 15 (white) instead of 1
//! - The expanded resolution means coordinates can exceed CHIP-8 limits
//!
//! # Extended Opcodes
//!
//! Extended instructions use the F0XX prefix with a 16-bit parameter:
//!
//! ```text
//! PC+0: 0xF0     (high byte)
//! PC+1: 0xXX     (subopcode)
//! PC+2: param_hi (parameter high byte)
//! PC+3: param_lo (parameter low byte)
//! ```
//!
//! Parameter nibbles are often used as register references:
//! - `px`: (param >> 12) & 0xF → Register X index
//! - `py`: (param >> 8) & 0xF → Register Y index
//! - `pn`: (param >> 4) & 0xF → Register N index
//! - `pm`: param & 0xF → Register M index
//! - `pkk`: param & 0xFF → 8-bit immediate value
//!
//! # Example: Running a Program
//!
//! ```
//! use chip8_stwo_vm::worms8::vm::{Worms8, StepOutcome};
//!
//! let mut vm = Worms8::with_seed(12345);
//!
//! // Load a simple program: LD V0, 5; JP 0x200
//! vm.load_rom(&[0x60, 0x05, 0x12, 0x00]);
//!
//! // Run 10 steps
//! for _ in 0..10 {
//!     match vm.step(false) {
//!         Ok(StepOutcome::Continue) => continue,
//!         Ok(StepOutcome::Halt) => break,
//!         Ok(StepOutcome::WaitForKey) => break,
//!         Err(e) => panic!("Execution error: {}", e),
//!     }
//! }
//!
//! assert_eq!(vm.state.v[0], 5);
//! ```
//!
//! # Terrain Integration
//!
//! The VM maintains a terrain collision mask separate from the display:
//!
//! ```
//! use chip8_stwo_vm::worms8::vm::Worms8;
//!
//! let mut vm = Worms8::new();
//!
//! // Set terrain at (100, 150)
//! vm.set_terrain(100, 150, true);
//!
//! // Query terrain
//! assert!(vm.terrain_solid(100, 150));
//! assert!(!vm.terrain_solid(100, 151));
//! ```
//!
//! Terrain opcodes (F010-F013) manipulate this collision mask for
//! game physics while display opcodes (F000-F008) handle visual rendering.
//!
//! # Random Number Generation
//!
//! The VM uses a deterministic xorshift32 RNG:
//!
//! - Seeded at VM creation via `with_seed()`
//! - Used by CXKK (RND) opcode
//! - Ensures reproducible execution for proofs and replays
//!
//! # Timers
//!
//! When `step(true)` is called, timers decrement:
//!
//! - **DT (Delay Timer)**: General purpose countdown
//! - **ST (Sound Timer)**: Beeps while non-zero

use super::display::Display;
use super::memory::Memory;
use super::opcodes::{decode, decode_extended, COS_TABLE, SIN_TABLE};
use super::state::Worms8State;

/// Result of executing a single step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepOutcome {
    /// Continue execution normally.
    Continue,
    /// VM is waiting for key input (Fx0A).
    WaitForKey,
    /// Halt instruction encountered.
    Halt,
}

/// WORMS-8 Virtual Machine.
#[derive(Clone)]
pub struct Worms8 {
    /// CPU state (registers, flags, stack).
    pub state: Worms8State,
    /// Memory subsystem (128KB).
    pub mem: Memory,
    /// Display subsystem (320×200×8bit).
    pub display: Display,
    /// Key states (CHIP-8 compatible 16 keys).
    keys: [bool; 16],
    /// RNG state for deterministic randomness.
    rng_state: u32,
    /// For Fx0A: waiting for key release.
    wait_key_release: Option<u8>,
    /// Terrain collision mask (separate from display for game logic).
    terrain: Vec<bool>,
}

impl Default for Worms8 {
    fn default() -> Self {
        Self::new()
    }
}

impl Worms8 {
    /// Create a new WORMS-8 VM.
    pub fn new() -> Self {
        Self {
            state: Worms8State::default(),
            mem: Memory::new(),
            display: Display::new(),
            keys: [false; 16],
            rng_state: 0xC0FFEE,
            wait_key_release: None,
            terrain: vec![false; 320 * 200],
        }
    }

    /// Create a new VM with a specific RNG seed.
    pub fn with_seed(seed: u32) -> Self {
        let mut vm = Self::new();
        vm.rng_state = seed;
        vm
    }

    /// Reset the VM to initial state.
    pub fn reset(&mut self) {
        self.state.reset();
        self.display.clear(0);
        self.keys = [false; 16];
        self.wait_key_release = None;
        self.terrain.fill(false);
    }

    /// Load a ROM into memory.
    pub fn load_rom(&mut self, rom: &[u8]) {
        self.mem.load_rom(rom);
        self.reset();
    }

    /// Set a key state.
    pub fn set_key(&mut self, key: u8, pressed: bool) {
        self.keys[(key & 0xF) as usize] = pressed;
    }

    /// Check if a key is pressed.
    pub fn is_key_pressed(&self, key: u8) -> bool {
        self.keys[(key & 0xF) as usize]
    }

    /// Get the current key mask (16 bits, one per key).
    pub fn key_mask(&self) -> u16 {
        let mut mask = 0u16;
        for (i, &pressed) in self.keys.iter().enumerate() {
            if pressed {
                mask |= 1u16 << i;
            }
        }
        mask
    }

    /// Generate a random byte using xorshift32.
    fn next_random(&mut self) -> u8 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x as u8
    }

    /// Check if a terrain pixel is solid.
    #[inline]
    pub fn terrain_solid(&self, x: u16, y: u16) -> bool {
        if (x as usize) < 320 && (y as usize) < 200 {
            self.terrain[(y as usize) * 320 + (x as usize)]
        } else {
            false
        }
    }

    /// Set terrain pixel state.
    #[inline]
    pub fn set_terrain(&mut self, x: u16, y: u16, solid: bool) {
        if (x as usize) < 320 && (y as usize) < 200 {
            self.terrain[(y as usize) * 320 + (x as usize)] = solid;
        }
    }

    /// Execute a single instruction.
    pub fn step(&mut self, timer_tick: bool) -> Result<StepOutcome, String> {
        let pc = self.state.pc;

        // Fetch opcode
        let hi = self.mem.read_u8(pc);
        let lo = self.mem.read_u8(pc + 1);
        let opcode = ((hi as u16) << 8) | (lo as u16);

        // Check for halt
        if opcode == 0x0000 {
            return Ok(StepOutcome::Halt);
        }

        let ins = decode(opcode);
        let x = ins.x as usize;
        let y = ins.y as usize;

        // Default: advance PC by 2
        let mut next_pc = pc + 2;

        match opcode {
            // ================================================================
            // Standard CHIP-8 opcodes (preserved for compatibility)
            // ================================================================

            // 00E0: CLS (CHIP-8 clear)
            0x00E0 => {
                // In WORMS-8, this clears to color 0
                self.display.clear(0);
            }

            // 00EE: RET
            0x00EE => {
                if self.state.sp == 0 {
                    return Err("Stack underflow".to_string());
                }
                self.state.sp -= 1;
                next_pc = self.state.stack[self.state.sp as usize];
            }

            // 00FD: EXIT
            0x00FD => {
                return Ok(StepOutcome::Halt);
            }

            // 1nnn: JP addr
            _ if opcode & 0xF000 == 0x1000 => {
                next_pc = ins.nnn as u32;
            }

            // 2nnn: CALL addr
            _ if opcode & 0xF000 == 0x2000 => {
                if self.state.sp >= 16 {
                    return Err("Stack overflow".to_string());
                }
                self.state.stack[self.state.sp as usize] = pc + 2;
                self.state.sp += 1;
                next_pc = ins.nnn as u32;
            }

            // 3xkk: SE Vx, byte
            _ if opcode & 0xF000 == 0x3000 => {
                if self.state.v[x] == ins.kk {
                    next_pc = pc + 4;
                }
            }

            // 4xkk: SNE Vx, byte
            _ if opcode & 0xF000 == 0x4000 => {
                if self.state.v[x] != ins.kk {
                    next_pc = pc + 4;
                }
            }

            // 5xy0: SE Vx, Vy
            _ if opcode & 0xF00F == 0x5000 => {
                if self.state.v[x] == self.state.v[y] {
                    next_pc = pc + 4;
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

            // 8xy4: ADD Vx, Vy (with carry)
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

            // 8xy6: SHR Vx
            _ if opcode & 0xF00F == 0x8006 => {
                self.state.v[0xF] = self.state.v[x] & 1;
                self.state.v[x] >>= 1;
            }

            // 8xy7: SUBN Vx, Vy
            _ if opcode & 0xF00F == 0x8007 => {
                let (res, borrow) = self.state.v[y].overflowing_sub(self.state.v[x]);
                self.state.v[x] = res;
                self.state.v[0xF] = if borrow { 0 } else { 1 };
            }

            // 8xyE: SHL Vx
            _ if opcode & 0xF00F == 0x800E => {
                self.state.v[0xF] = (self.state.v[x] >> 7) & 1;
                self.state.v[x] <<= 1;
            }

            // 9xy0: SNE Vx, Vy
            _ if opcode & 0xF00F == 0x9000 => {
                if self.state.v[x] != self.state.v[y] {
                    next_pc = pc + 4;
                }
            }

            // Annn: LD I, addr
            _ if opcode & 0xF000 == 0xA000 => {
                self.state.i = ins.nnn as u32;
            }

            // Bnnn: JP V0, addr
            _ if opcode & 0xF000 == 0xB000 => {
                next_pc = (ins.nnn as u32) + (self.state.v[0] as u32);
            }

            // Cxkk: RND Vx, byte
            _ if opcode & 0xF000 == 0xC000 => {
                self.state.v[x] = self.next_random() & ins.kk;
            }

            // Dxyn: DRW Vx, Vy, n (simplified for WORMS-8)
            // In WORMS-8, this draws a 1-bit sprite to the display using XOR
            _ if opcode & 0xF000 == 0xD000 => {
                let vx = self.state.v[x] as u16;
                let vy = self.state.v[y] as u16;
                let n = ins.n as usize;
                let mut collision = false;

                for row in 0..n {
                    let sprite_byte = self.mem.read_u8(self.state.i + row as u32);
                    let py = vy + row as u16;
                    if py >= 200 {
                        continue;
                    }

                    for bit in 0..8 {
                        if (sprite_byte & (0x80 >> bit)) != 0 {
                            let px = vx + bit;
                            if px >= 320 {
                                continue;
                            }

                            let current = self.display.get_pixel(px, py);
                            if current != 0 {
                                collision = true;
                            }
                            // XOR: if current is 0, set to 1; if 1, set to 0
                            let new_color = if current == 0 { 15 } else { 0 }; // White/Black
                            self.display.set_pixel(px, py, new_color);
                        }
                    }
                }

                self.state.v[0xF] = if collision { 1 } else { 0 };
            }

            // Ex9E: SKP Vx
            _ if opcode & 0xF0FF == 0xE09E => {
                if self.keys[(self.state.v[x] & 0xF) as usize] {
                    next_pc = pc + 4;
                }
            }

            // ExA1: SKNP Vx
            _ if opcode & 0xF0FF == 0xE0A1 => {
                if !self.keys[(self.state.v[x] & 0xF) as usize] {
                    next_pc = pc + 4;
                }
            }

            // Fx07: LD Vx, DT
            _ if opcode & 0xF0FF == 0xF007 => {
                self.state.v[x] = self.state.dt;
            }

            // Fx0A: LD Vx, K (wait for key)
            _ if opcode & 0xF0FF == 0xF00A => {
                if let Some(key) = self.wait_key_release {
                    if !self.keys[key as usize] {
                        self.wait_key_release = None;
                    } else {
                        next_pc = pc;
                    }
                } else if let Some((idx, _)) = self.keys.iter().enumerate().find(|(_, &p)| p) {
                    self.state.v[x] = idx as u8;
                    self.wait_key_release = Some(idx as u8);
                    next_pc = pc;
                } else {
                    next_pc = pc;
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
                self.state.i = self.state.i.wrapping_add(self.state.v[x] as u32);
            }

            // ================================================================
            // WORMS-8 Extended opcodes (F0XX format)
            // Must be checked BEFORE standard Fx00 opcodes!
            // ================================================================

            // F0XX: Extended instruction prefix (high byte = 0xF0)
            _ if opcode & 0xFF00 == 0xF000 => {
                next_pc = self.execute_extended(pc, opcode)?;
            }

            // Fx29: LD F, Vx (font)
            _ if opcode & 0xF0FF == 0xF029 => {
                self.state.i = Memory::font_addr(self.state.v[x]);
            }

            // Fx33: LD B, Vx (BCD) - Note: F033 is caught by extended opcodes above
            _ if opcode & 0xF0FF == 0xF033 => {
                let vx = self.state.v[x];
                self.mem.write_u8(self.state.i, vx / 100);
                self.mem.write_u8(self.state.i + 1, (vx / 10) % 10);
                self.mem.write_u8(self.state.i + 2, vx % 10);
            }

            // Fx55: LD [I], Vx
            _ if opcode & 0xF0FF == 0xF055 => {
                for idx in 0..=ins.x as u32 {
                    self.mem.write_u8(self.state.i + idx, self.state.v[idx as usize]);
                }
            }

            // Fx65: LD Vx, [I]
            _ if opcode & 0xF0FF == 0xF065 => {
                for idx in 0..=ins.x as u32 {
                    self.state.v[idx as usize] = self.mem.read_u8(self.state.i + idx);
                }
            }

            _ => {
                return Err(format!("Unknown opcode 0x{:04X} at PC=0x{:08X}", opcode, pc));
            }
        }

        self.state.pc = next_pc;

        // Timer tick
        if timer_tick {
            if self.state.dt > 0 {
                self.state.dt -= 1;
            }
            if self.state.st > 0 {
                self.state.st -= 1;
            }
        }

        // Check for wait state
        if opcode & 0xF0FF == 0xF00A && self.state.pc == pc {
            return Ok(StepOutcome::WaitForKey);
        }

        Ok(StepOutcome::Continue)
    }

    /// Execute an extended WORMS-8 opcode.
    fn execute_extended(&mut self, pc: u32, opcode: u16) -> Result<u32, String> {
        // Extended opcode format: F0XX where XX is the subopcode
        let subop = opcode & 0x00FF;

        // Fetch parameter word for 4-byte instructions
        let param = self.mem.read_u16(pc + 2);
        let _ins = decode_extended(opcode, param);

        // Extract nibbles from param word for register references
        let px = ((param >> 12) & 0xF) as usize;
        let py = ((param >> 8) & 0xF) as usize;
        let pn = ((param >> 4) & 0xF) as usize;
        let pm = (param & 0xF) as usize;
        let pkk = (param & 0xFF) as u8;

        match subop {
            // ============================================================
            // Display operations (F00X)
            // ============================================================

            // F000: CLS256 - Clear display to color in next byte
            0x00 => {
                let color = (param >> 8) as u8;
                self.display.clear(color);
                return Ok(pc + 4);
            }

            // F001: SETPAL - Set palette entry from [I]
            0x01 => {
                let index = pkk;
                let r = self.mem.read_u8(self.state.i);
                let g = self.mem.read_u8(self.state.i + 1);
                let b = self.mem.read_u8(self.state.i + 2);
                self.display.set_palette_entry(index, r, g, b);
                return Ok(pc + 4);
            }

            // F002: PSET - Set pixel at (VX, VY) to color NN
            0x02 => {
                let vx = self.state.v[px] as u16;
                let vy = self.state.v[py] as u16;
                self.display.set_pixel(vx, vy, pkk);
                return Ok(pc + 4);
            }

            // F003: PGET - Get pixel at (VX, VY) into VN
            0x03 => {
                let vx = self.state.v[px] as u16;
                let vy = self.state.v[py] as u16;
                let color = self.display.get_pixel(vx, vy);
                self.state.v[pn] = color;
                return Ok(pc + 4);
            }

            // F004: LINE - Draw line from (VX, VY) to (VN, VM) with color VF
            0x04 => {
                let x1 = self.state.v[px] as i16;
                let y1 = self.state.v[py] as i16;
                let x2 = self.state.v[pn] as i16;
                let y2 = self.state.v[pm] as i16;
                let color = self.state.v[0xF];
                self.display.line(x1, y1, x2, y2, color);
                return Ok(pc + 4);
            }

            // F005: CIRCLE - Draw circle at (VX, VY) with radius VN, color VM
            0x05 => {
                let cx = self.state.v[px] as i16;
                let cy = self.state.v[py] as i16;
                let radius = self.state.v[pn] as i16;
                let color = self.state.v[pm];
                self.display.circle(cx, cy, radius, color);
                return Ok(pc + 4);
            }

            // F006: FILL - Flood fill from (VX, VY) with color VN
            0x06 => {
                let x = self.state.v[px] as u16;
                let y = self.state.v[py] as u16;
                let color = self.state.v[pn];
                self.display.flood_fill(x, y, color);
                return Ok(pc + 4);
            }

            // F007: BLIT - Blit W×H sprite from [I] to (VX, VY)
            0x07 => {
                let x = self.state.v[px] as u16;
                let y = self.state.v[py] as u16;
                let w = self.state.v[pn];
                let h = self.state.v[pm];
                let size = (w as usize) * (h as usize);
                let sprite = self.mem.slice(self.state.i, size);
                self.display.blit(sprite, x, y, w, h, Some(0)); // Color 0 = transparent
                return Ok(pc + 4);
            }

            // F008: RECT - Fill rectangle at (VX, VY) with size (VN, VM), color in param low byte
            0x08 => {
                let x = self.state.v[px] as u16;
                let y = self.state.v[py] as u16;
                let w = self.state.v[pn] as u16;
                let h = self.state.v[pm] as u16;
                let color = pkk;
                self.display.rect(x, y, w, h, color);
                return Ok(pc + 4);
            }

            // ============================================================
            // Terrain operations (F01X)
            // ============================================================

            // F010: EXPLODE - Create explosion at (VX, VY) with radius VN
            0x10 => {
                let cx = self.state.v[px] as i16;
                let cy = self.state.v[py] as i16;
                let radius = self.state.v[pn] as i16;
                let r2 = (radius * radius) as i32;

                // Remove terrain in circle
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        let d2 = (dx * dx + dy * dy) as i32;
                        if d2 <= r2 {
                            let px = cx + dx;
                            let py = cy + dy;
                            if px >= 0 && py >= 0 && px < 320 && py < 200 {
                                self.set_terrain(px as u16, py as u16, false);
                                // Also clear display pixel (set to sky color 0)
                                self.display.set_pixel(px as u16, py as u16, 0);
                            }
                        }
                    }
                }
                return Ok(pc + 4);
            }

            // F011: COLLAPSE - Apply gravity to terrain column VX
            0x11 => {
                let col = self.state.v[px] as usize;
                if col < 320 {
                    // Find empty spaces and drop terrain above
                    for y in (0..199).rev() {
                        if !self.terrain_solid(col as u16, y as u16) {
                            // Empty space, look for terrain above to drop
                            for above in (0..y).rev() {
                                if self.terrain_solid(col as u16, above as u16) {
                                    // Move this terrain down
                                    let color = self.display.get_pixel(col as u16, above as u16);
                                    self.set_terrain(col as u16, above as u16, false);
                                    self.display.set_pixel(col as u16, above as u16, 0);
                                    self.set_terrain(col as u16, y as u16, true);
                                    self.display.set_pixel(col as u16, y as u16, color);
                                    break;
                                }
                            }
                        }
                    }
                }
                return Ok(pc + 4);
            }

            // F012: TSAMPLE - Sample terrain at (VX, VY), result in VN
            0x12 => {
                let x = self.state.v[px] as u16;
                let y = self.state.v[py] as u16;
                let solid = if self.terrain_solid(x, y) { 1 } else { 0 };
                self.state.v[pn] = solid;
                return Ok(pc + 4);
            }

            // F013: TLINE - Line-of-sight from (VX, VY) to (VN, VM), result in VF
            0x13 => {
                let x1 = self.state.v[px] as i16;
                let y1 = self.state.v[py] as i16;
                let x2 = self.state.v[pn] as i16;
                let y2 = self.state.v[pm] as i16;

                // Bresenham line check for terrain collision
                let mut blocked = false;
                let dx = (x2 - x1).abs();
                let dy = -(y2 - y1).abs();
                let sx: i16 = if x1 < x2 { 1 } else { -1 };
                let sy: i16 = if y1 < y2 { 1 } else { -1 };
                let mut err = dx + dy;
                let mut x = x1;
                let mut y = y1;

                loop {
                    if x >= 0 && y >= 0 && x < 320 && y < 200 {
                        if self.terrain_solid(x as u16, y as u16) {
                            blocked = true;
                            break;
                        }
                    }

                    if x == x2 && y == y2 {
                        break;
                    }

                    let e2 = 2 * err;
                    if e2 >= dy {
                        err += dy;
                        x += sx;
                    }
                    if e2 <= dx {
                        err += dx;
                        y += sy;
                    }
                }

                self.state.v[0xF] = if blocked { 0 } else { 1 }; // 1 = clear, 0 = blocked
                return Ok(pc + 4);
            }

            // ============================================================
            // Physics operations (F02X)
            // ============================================================

            // F020: SETVEL - Set velocity X0=VX (signed), X1=VY (signed)
            0x20 => {
                // Interpret V registers as signed and convert to 16-bit
                self.state.x[0] = (self.state.v[px] as i8) as i16 as u16;
                self.state.x[1] = (self.state.v[py] as i8) as i16 as u16;
                return Ok(pc + 4);
            }

            // F021: ADDVEL - Add to velocity X0+=VX, X1+=VY (signed)
            0x21 => {
                let dx = (self.state.v[px] as i8) as i16;
                let dy = (self.state.v[py] as i8) as i16;
                self.state.x[0] = (self.state.x[0] as i16).wrapping_add(dx) as u16;
                self.state.x[1] = (self.state.x[1] as i16).wrapping_add(dy) as u16;
                return Ok(pc + 4);
            }

            // F022: STEP - Apply velocity to position X2,X3, check collision
            0x22 => {
                let vx = self.state.x[0] as i16;
                let vy = self.state.x[1] as i16;
                let mut px = self.state.x[2] as i16;
                let mut py = self.state.x[3] as i16;

                // Move and check collision
                let new_px = px + vx / 16; // Fixed point (4.4 for sub-pixel)
                let new_py = py + vy / 16;

                let mut collision = false;
                if new_px >= 0 && new_py >= 0 && new_px < 320 && new_py < 200 {
                    if self.terrain_solid(new_px as u16, new_py as u16) {
                        collision = true;
                    } else {
                        px = new_px;
                        py = new_py;
                    }
                } else {
                    collision = true; // Out of bounds = collision
                }

                self.state.x[2] = px as u16;
                self.state.x[3] = py as u16;
                self.state.v[0xF] = if collision { 1 } else { 0 };
                return Ok(pc + 4);
            }

            // F023: BOUNCE - Reflect velocity with elasticity NN/256
            0x23 => {
                let elasticity = pkk as i16;
                // Simple bounce: negate and scale velocity
                let vx = self.state.x[0] as i16;
                let vy = self.state.x[1] as i16;
                self.state.x[0] = ((-vx as i32 * elasticity as i32) / 256) as i16 as u16;
                self.state.x[1] = ((-vy as i32 * elasticity as i32) / 256) as i16 as u16;
                return Ok(pc + 4);
            }

            // ============================================================
            // 16-bit Math operations (F03X)
            // ============================================================

            // F030: ADD16 - Xn = VX:VY + Xn
            0x30 => {
                let n = (param >> 12) & 0x3;
                let vx_idx = ((param >> 8) & 0xF) as usize;
                let vy_idx = ((param >> 4) & 0xF) as usize;
                let value = self.state.combine_v(vx_idx as u8, vy_idx as u8);
                let (result, carry) = self.state.x[n as usize].overflowing_add(value);
                self.state.x[n as usize] = result;
                self.state.flags.carry = carry;
                self.state.flags.zero = result == 0;
                return Ok(pc + 4);
            }

            // F031: SUB16 - Xn = Xn - VX:VY
            0x31 => {
                let n = (param >> 12) & 0x3;
                let vx_idx = ((param >> 8) & 0xF) as usize;
                let vy_idx = ((param >> 4) & 0xF) as usize;
                let value = self.state.combine_v(vx_idx as u8, vy_idx as u8);
                let (result, borrow) = self.state.x[n as usize].overflowing_sub(value);
                self.state.x[n as usize] = result;
                self.state.flags.carry = !borrow;
                self.state.flags.zero = result == 0;
                return Ok(pc + 4);
            }

            // F032: MUL8 - ACC = VX × VY
            0x32 => {
                let vx = self.state.v[px] as u16;
                let vy = self.state.v[py] as u16;
                self.state.acc = vx * vy;
                self.state.flags.zero = self.state.acc == 0;
                return Ok(pc + 4);
            }

            // F033: DIV16 - ACC = ACC / VX, VF = remainder
            0x33 => {
                let vx = self.state.v[px] as u16;
                if vx == 0 {
                    // Division by zero: ACC = 0xFFFF, VF = 0
                    self.state.acc = 0xFFFF;
                    self.state.v[0xF] = 0;
                } else {
                    let remainder = (self.state.acc % vx) as u8;
                    self.state.acc /= vx;
                    self.state.v[0xF] = remainder;
                }
                self.state.flags.zero = self.state.acc == 0;
                return Ok(pc + 4);
            }

            // F034: SIN - ACC = sin(VX) × 256
            0x34 => {
                let angle = self.state.v[px] as usize;
                self.state.acc = SIN_TABLE[angle] as u16;
                return Ok(pc + 4);
            }

            // F035: COS - ACC = cos(VX) × 256
            0x35 => {
                let angle = self.state.v[px] as usize;
                self.state.acc = COS_TABLE[angle] as u16;
                return Ok(pc + 4);
            }

            // F036: LDXACC - Xn = ACC
            0x36 => {
                let n = (param >> 12) & 0x3;
                self.state.x[n as usize] = self.state.acc;
                return Ok(pc + 4);
            }

            // F037: STXACC - ACC = Xn
            0x37 => {
                let n = (param >> 12) & 0x3;
                self.state.acc = self.state.x[n as usize];
                return Ok(pc + 4);
            }

            // F038: LDX16 - Xn = VX:VY
            0x38 => {
                let n = (param >> 12) & 0x3;
                let vx_idx = ((param >> 8) & 0xF) as usize;
                let vy_idx = ((param >> 4) & 0xF) as usize;
                self.state.x[n as usize] = self.state.combine_v(vx_idx as u8, vy_idx as u8);
                return Ok(pc + 4);
            }

            // F039: STX16 - VX:VY = Xn
            0x39 => {
                let n = (param >> 12) & 0x3;
                let vx_idx = ((param >> 8) & 0xF) as usize;
                let vy_idx = ((param >> 4) & 0xF) as usize;
                let value = self.state.x[n as usize];
                self.state.v[vx_idx] = (value >> 8) as u8;
                self.state.v[vy_idx] = value as u8;
                return Ok(pc + 4);
            }

            // ============================================================
            // Sound operations (F04X) - Stub implementations
            // ============================================================

            // F040: PLAY - Play sample from [I]
            0x40 => {
                // Sound not implemented yet
                return Ok(pc + 4);
            }

            // F041: TONE - Play tone
            0x41 => {
                // Sound not implemented yet
                return Ok(pc + 4);
            }

            _ => {
                return Err(format!("Unknown extended opcode F0{:02X}", subop));
            }
        }
    }

    /// Run for up to max_steps instructions.
    pub fn run(&mut self, max_steps: usize) -> Result<usize, String> {
        for step in 0..max_steps {
            match self.step(false)? {
                StepOutcome::Continue => {}
                StepOutcome::WaitForKey => {}
                StepOutcome::Halt => return Ok(step),
            }
        }
        Ok(max_steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper to create a VM with a program loaded.
    fn vm_with_program(program: &[u8]) -> Worms8 {
        let mut vm = Worms8::new();
        vm.load_rom(program);
        vm
    }

    /// Execute one step.
    fn step(vm: &mut Worms8) -> StepOutcome {
        vm.step(false).unwrap()
    }

    // ========================================================================
    // Standard CHIP-8 opcode tests (compatibility)
    // ========================================================================

    #[test]
    fn test_6xkk_ld() {
        let mut vm = vm_with_program(&[0x6A, 0x42]);
        step(&mut vm);
        assert_eq!(vm.state.v[0xA], 0x42);
    }

    #[test]
    fn test_7xkk_add() {
        let mut vm = vm_with_program(&[
            0x60, 0x10, // LD V0, 0x10
            0x70, 0x05, // ADD V0, 0x05
        ]);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.v[0], 0x15);
    }

    #[test]
    fn test_1nnn_jp() {
        let mut vm = vm_with_program(&[0x12, 0x10]);
        step(&mut vm);
        assert_eq!(vm.state.pc, 0x210);
    }

    #[test]
    fn test_2nnn_call_and_00ee_ret() {
        let mut vm = vm_with_program(&[
            0x22, 0x06, // CALL 0x206
            0x00, 0x00, // padding
            0x00, 0x00, // padding
            0x00, 0xEE, // RET
        ]);
        step(&mut vm);
        assert_eq!(vm.state.pc, 0x206);
        assert_eq!(vm.state.sp, 1);

        step(&mut vm);
        assert_eq!(vm.state.pc, 0x202);
        assert_eq!(vm.state.sp, 0);
    }

    #[test]
    fn test_8xy4_add_with_carry() {
        let mut vm = vm_with_program(&[
            0x60, 0xFF, // LD V0, 0xFF
            0x61, 0x02, // LD V1, 0x02
            0x80, 0x14, // ADD V0, V1
        ]);
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.v[0], 0x01);
        assert_eq!(vm.state.v[0xF], 1);
    }

    // ========================================================================
    // Extended Display opcode tests (F00X)
    // ========================================================================

    #[test]
    fn test_f000_cls256() {
        let mut vm = vm_with_program(&[
            0xF0, 0x00, // F000: CLS256
            0x05, 0x00, // param: color 5
        ]);
        vm.display.set_pixel(100, 100, 42); // Set a pixel first
        step(&mut vm);
        assert_eq!(vm.display.get_pixel(100, 100), 5);
        assert_eq!(vm.state.pc, 0x204); // 4-byte instruction
    }

    #[test]
    fn test_f002_pset() {
        let mut vm = vm_with_program(&[
            0x60, 0x32, // LD V0, 50
            0x61, 0x64, // LD V1, 100
            0xF0, 0x02, // F002: PSET
            0x01, 0x0F, // param: VX=V0, VY=V1, color=0x0F
        ]);
        step(&mut vm); // LD V0
        step(&mut vm); // LD V1
        step(&mut vm); // PSET
        assert_eq!(vm.display.get_pixel(50, 100), 0x0F);
    }

    #[test]
    fn test_f003_pget() {
        let mut vm = vm_with_program(&[
            0x60, 0x32, // LD V0, 50
            0x61, 0x64, // LD V1, 100
            0xF0, 0x03, // F003: PGET
            0x01, 0x20, // param: VX=V0, VY=V1, result in V2
        ]);
        vm.display.set_pixel(50, 100, 42);
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.v[2], 42);
    }

    #[test]
    fn test_f004_line() {
        let mut vm = vm_with_program(&[
            0x60, 0x00, // LD V0, 0 (x1)
            0x61, 0x00, // LD V1, 0 (y1)
            0x62, 0x0A, // LD V2, 10 (x2)
            0x63, 0x00, // LD V3, 0 (y2)
            0x6F, 0x07, // LD VF, 7 (color)
            0xF0, 0x04, // F004: LINE
            0x01, 0x23, // param: (V0,V1) to (V2,V3)
        ]);
        for _ in 0..6 {
            step(&mut vm);
        }
        // Check horizontal line from (0,0) to (10,0)
        for x in 0..=10 {
            assert_eq!(vm.display.get_pixel(x, 0), 7);
        }
    }

    #[test]
    fn test_f008_rect() {
        let mut vm = vm_with_program(&[
            0x60, 0x0A, // LD V0, 10
            0x61, 0x14, // LD V1, 20
            0x62, 0x05, // LD V2, 5
            0x63, 0x03, // LD V3, 3
            0xF0, 0x08, // RECT
            0x01, 0x23, // V0, V1, V2, V3, color=0x23
        ]);
        for _ in 0..5 {
            step(&mut vm);
        }
        // Rectangle at (10, 20) with size 5x3
        assert_eq!(vm.display.get_pixel(10, 20), 0x23);
        assert_eq!(vm.display.get_pixel(14, 22), 0x23);
    }

    // ========================================================================
    // Extended Math opcode tests (F03X)
    // ========================================================================

    #[test]
    fn test_f032_mul8() {
        let mut vm = vm_with_program(&[
            0x60, 0x0A, // LD V0, 10
            0x61, 0x14, // LD V1, 20
            0xF0, 0x32, // MUL8
            0x01, 0x00, // V0 × V1
        ]);
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.acc, 200); // 10 × 20
    }

    #[test]
    fn test_f033_div16() {
        let mut vm = vm_with_program(&[
            0x60, 0x07, // LD V0, 7 (divisor)
            0xF0, 0x33, // DIV16
            0x00, 0x00, // V0 as divisor
        ]);
        vm.state.acc = 100; // dividend
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.acc, 14); // 100 / 7 = 14
        assert_eq!(vm.state.v[0xF], 2); // 100 % 7 = 2
    }

    #[test]
    fn test_f034_sin() {
        let mut vm = vm_with_program(&[
            0x60, 0x40, // LD V0, 64 (90 degrees)
            0xF0, 0x34, // SIN
            0x00, 0x00, // V0 as angle
        ]);
        step(&mut vm);
        step(&mut vm);
        // sin(90°) ≈ 1, scaled by 256 ≈ 256
        let sin_val = vm.state.acc as i16;
        assert!((sin_val - 256).abs() <= 2);
    }

    #[test]
    fn test_f035_cos() {
        let mut vm = vm_with_program(&[
            0x60, 0x00, // LD V0, 0 (0 degrees)
            0xF0, 0x35, // COS
            0x00, 0x00, // V0 as angle
        ]);
        step(&mut vm);
        step(&mut vm);
        // cos(0°) = 1, scaled by 256 = 256
        let cos_val = vm.state.acc as i16;
        assert!((cos_val - 256).abs() <= 2);
    }

    #[test]
    fn test_f030_add16() {
        let mut vm = vm_with_program(&[
            0x60, 0x12, // LD V0, 0x12 (high byte)
            0x61, 0x34, // LD V1, 0x34 (low byte)
            0xF0, 0x30, // ADD16
            0x00, 0x10, // Xn=0, VX=V0, VY=V1
        ]);
        vm.state.x[0] = 0x0100; // Initial value
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.x[0], 0x1334); // 0x0100 + 0x1234
    }

    #[test]
    fn test_f031_sub16() {
        let mut vm = vm_with_program(&[
            0x60, 0x00, // LD V0, 0x00
            0x61, 0x10, // LD V1, 0x10
            0xF0, 0x31, // SUB16
            0x00, 0x10, // Xn=0, VX=V0, VY=V1
        ]);
        vm.state.x[0] = 0x1234;
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.x[0], 0x1224); // 0x1234 - 0x0010
    }

    #[test]
    fn test_f038_ldx16() {
        let mut vm = vm_with_program(&[
            0x60, 0xAB, // LD V0, 0xAB
            0x61, 0xCD, // LD V1, 0xCD
            0xF0, 0x38, // LDX16
            0x20, 0x10, // X2 = V0:V1
        ]);
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.x[2], 0xABCD);
    }

    #[test]
    fn test_f039_stx16() {
        let mut vm = vm_with_program(&[
            0xF0, 0x39, // STX16
            0x10, 0x10, // V0:V1 = X1
        ]);
        vm.state.x[1] = 0xDEAD;
        step(&mut vm);
        assert_eq!(vm.state.v[0], 0xDE);
        assert_eq!(vm.state.v[1], 0xAD);
    }

    // ========================================================================
    // Extended Physics opcode tests (F02X)
    // ========================================================================

    #[test]
    fn test_f020_setvel() {
        let mut vm = vm_with_program(&[
            0x60, 0x10, // LD V0, 16 (positive)
            0x61, 0xF0, // LD V1, -16 (signed)
            0xF0, 0x20, // SETVEL
            0x01, 0x00, // VX=V0, VY=V1
        ]);
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.x[0], 16);
        assert_eq!(vm.state.x[1] as i16, -16);
    }

    #[test]
    fn test_f021_addvel() {
        let mut vm = vm_with_program(&[
            0x60, 0x05, // LD V0, 5
            0x61, 0x02, // LD V1, 2
            0xF0, 0x21, // ADDVEL
            0x01, 0x00,
        ]);
        vm.state.x[0] = 10;
        vm.state.x[1] = 20;
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.x[0], 15); // 10 + 5
        assert_eq!(vm.state.x[1], 22); // 20 + 2
    }

    // ========================================================================
    // Extended Terrain opcode tests (F01X)
    // ========================================================================

    #[test]
    fn test_f012_tsample() {
        let mut vm = vm_with_program(&[
            0x60, 0x32, // LD V0, 50
            0x61, 0x64, // LD V1, 100
            0xF0, 0x12, // TSAMPLE
            0x01, 0x20, // result in V2
        ]);
        vm.set_terrain(50, 100, true);
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        assert_eq!(vm.state.v[2], 1); // Solid

        // Test air
        let mut vm2 = vm_with_program(&[
            0x60, 0x33, // LD V0, 51
            0x61, 0x64, // LD V1, 100
            0xF0, 0x12, // TSAMPLE
            0x01, 0x20,
        ]);
        step(&mut vm2);
        step(&mut vm2);
        step(&mut vm2);
        assert_eq!(vm2.state.v[2], 0); // Air
    }

    #[test]
    fn test_f010_explode() {
        let mut vm = vm_with_program(&[
            0x60, 0x32, // LD V0, 50 (cx)
            0x61, 0x64, // LD V1, 100 (cy)
            0x62, 0x05, // LD V2, 5 (radius)
            0xF0, 0x10, // EXPLODE
            0x01, 0x20, // VX=V0, VY=V1, VN=V2
        ]);

        // Set terrain in the area
        for dx in -10..=10i16 {
            for dy in -10..=10i16 {
                let x = (50 + dx) as u16;
                let y = (100 + dy) as u16;
                vm.set_terrain(x, y, true);
                vm.display.set_pixel(x, y, 48); // Terrain color
            }
        }

        step(&mut vm);
        step(&mut vm);
        step(&mut vm);
        step(&mut vm);

        // Center should be cleared
        assert!(!vm.terrain_solid(50, 100));
        assert_eq!(vm.display.get_pixel(50, 100), 0);

        // Outside radius should still be terrain
        assert!(vm.terrain_solid(60, 100));
    }

    #[test]
    fn test_f013_tline() {
        let mut vm = vm_with_program(&[
            0x60, 0x00, // V0 = 0 (x1)
            0x61, 0x00, // V1 = 0 (y1)
            0x62, 0x0A, // V2 = 10 (x2)
            0x63, 0x00, // V3 = 0 (y2)
            0xF0, 0x13, // TLINE
            0x01, 0x23, // (V0,V1) to (V2,V3)
        ]);

        // Clear path
        for _ in 0..5 {
            step(&mut vm);
        }
        assert_eq!(vm.state.v[0xF], 1); // Clear line of sight

        // Now block with terrain
        let mut vm2 = vm_with_program(&[
            0x60, 0x00, // V0 = 0
            0x61, 0x00, // V1 = 0
            0x62, 0x0A, // V2 = 10
            0x63, 0x00, // V3 = 0
            0xF0, 0x13, // TLINE
            0x01, 0x23,
        ]);
        vm2.set_terrain(5, 0, true); // Block at x=5
        for _ in 0..5 {
            step(&mut vm2);
        }
        assert_eq!(vm2.state.v[0xF], 0); // Blocked
    }
}
