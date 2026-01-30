//! Interactive UI for playing CHIP-8 games.
//!
//! Uses minifb for windowed display and keyboard input.

use crate::chip8::{Chip8, StepOutcome};
use crate::trace::InputRecording;
use minifb::{Key, Scale, Window, WindowOptions};

/// CHIP-8 keypad layout mapped to keyboard:
/// ```text
/// Keypad:       Keyboard:
/// 1 2 3 C       1 2 3 4
/// 4 5 6 D       Q W E R
/// 7 8 9 E       A S D F
/// A 0 B F       Z X C V
/// ```
const CHIP8_KEY_MAP: [(u8, Key); 16] = [
    (0x0, Key::X),
    (0x1, Key::Key1),
    (0x2, Key::Key2),
    (0x3, Key::Key3),
    (0x4, Key::Q),
    (0x5, Key::W),
    (0x6, Key::E),
    (0x7, Key::A),
    (0x8, Key::S),
    (0x9, Key::D),
    (0xA, Key::Z),
    (0xB, Key::C),
    (0xC, Key::Key4),
    (0xD, Key::R),
    (0xE, Key::F),
    (0xF, Key::V),
];

/// Color palette for rendering.
const COLOR_OFF: u32 = 0x00_10_10_10; // Dark gray
const COLOR_PLANE0: u32 = 0x00_00_FF_00; // Green (plane 0 only)
const COLOR_PLANE1: u32 = 0x00_FF_00_00; // Red (plane 1 only)
const COLOR_BOTH: u32 = 0x00_FF_FF_00; // Yellow (both planes)

/// Interactive game session result.
pub struct GameSession {
    /// Recorded key inputs.
    pub inputs: InputRecording,
    /// Number of steps executed.
    pub steps: u64,
    /// RNG seed used.
    pub seed: u32,
}

/// Configuration for interactive play.
pub struct PlayConfig {
    /// Target steps per second (CPU frequency).
    pub steps_per_second: u32,
    /// Maximum steps to execute (0 = unlimited until window closes).
    pub max_steps: u64,
    /// Window scale factor.
    pub scale: Scale,
    /// RNG seed.
    pub seed: u32,
    /// Enable debug output.
    pub debug: bool,
}

impl Default for PlayConfig {
    fn default() -> Self {
        Self {
            steps_per_second: 20000, // High speed reduces XOR flicker significantly
            max_steps: 0,
            scale: Scale::X8,
            seed: 0xC0FFEE,
            debug: false,
        }
    }
}

/// Play a CHIP-8 game interactively and record inputs.
///
/// Returns a GameSession containing the recorded inputs that can be
/// used to deterministically replay and prove the execution.
pub fn play_game(vm: &mut Chip8, config: PlayConfig) -> Result<GameSession, String> {
    let (width, height) = vm.display.dimensions();

    let mut window = Window::new(
        "CHIP-8 - Press ESC to finish and prove",
        width,
        height,
        WindowOptions {
            scale: config.scale,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("Failed to create window: {}", e))?;

    // Set target FPS
    window.set_target_fps(60);

    let steps_per_frame = config.steps_per_second / 60;
    let mut inputs = InputRecording::with_timer_rate(config.steps_per_second);
    let mut step: u64 = 0;
    let mut buffer = vec![COLOR_OFF; width * height];
    let mut prev_keys = [false; 16];
    let mut detailed_log_until: u64 = 0; // Log all instructions until this step

    // Set initial RNG state
    vm.set_rng_state(config.seed);

    while window.is_open() && !window.is_key_down(Key::Escape) {
        // Check for max steps
        if config.max_steps > 0 && step >= config.max_steps {
            break;
        }

        // Process key state changes and record them
        for &(chip8_key, keyboard_key) in &CHIP8_KEY_MAP {
            let is_pressed = window.is_key_down(keyboard_key);
            let was_pressed = prev_keys[chip8_key as usize];

            if is_pressed != was_pressed {
                // Record the key event
                inputs.record(step, chip8_key, is_pressed);
                vm.set_key(chip8_key, is_pressed);
                prev_keys[chip8_key as usize] = is_pressed;
                if config.debug {
                    eprintln!(
                        "[{:6}] KEY {:X} {} (PC={:04X})",
                        step,
                        chip8_key,
                        if is_pressed { "DOWN" } else { "UP" },
                        vm.state.pc
                    );
                }
            }
        }

        // Execute steps for this frame
        // Timer ticks at 60Hz (once per frame), not per instruction
        let mut timer_ticked = false;
        let mut wait_for_key_count = 0u32;
        for _ in 0..steps_per_frame {
            if config.max_steps > 0 && step >= config.max_steps {
                break;
            }

            // Only tick timer once per frame (60 Hz), not every instruction
            let tick_timer = !timer_ticked;
            timer_ticked = true;

            // Debug: capture state before step
            let pc_before = vm.state.pc;
            let dt_before = vm.state.dt;
            let opcode = vm.mem.read_u16_be(pc_before);

            let result = vm.step(tick_timer, None);

            // Debug: check if delay timer changed
            if config.debug && dt_before != vm.state.dt && dt_before > 0 {
                eprintln!(
                    "[{:6}] DT: {} -> {} (tick={})",
                    step, dt_before, vm.state.dt, tick_timer
                );
            }

            match result {
                Ok(StepOutcome::Continue) => {
                    if config.debug {
                        // Print every instruction for first 50 steps, then every 500th
                        // Also print all DRW instructions (Dxyn), CLS (00E0), and mode changes
                        let is_draw = (opcode & 0xF000) == 0xD000;
                        let is_plane = (opcode & 0xF0FF) == 0xF001;
                        let is_cls = opcode == 0x00E0;
                        let is_hires = opcode == 0x00FF;
                        let is_lores = opcode == 0x00FE;
                        let is_detailed = step < detailed_log_until;

                        // If we just drew a 1-pixel projectile (Dxy1), log next 100 instructions
                        if is_draw && (opcode & 0x000F) == 1 {
                            detailed_log_until = step + 100;
                            eprintln!("[{:6}] >>> PROJECTILE DRAW - enabling detailed log for next 100 steps", step);
                        }

                        if step < 50 || step % 500 == 0 || is_draw || is_plane || is_cls || is_hires || is_lores || is_detailed {
                            let extra = if is_draw {
                                // Show coordinates for draw instructions (Vx, Vy from Dxyn)
                                let x_reg = ((opcode >> 8) & 0x0F) as usize;
                                let y_reg = ((opcode >> 4) & 0x0F) as usize;
                                let vx = vm.state.v[x_reg];
                                let vy = vm.state.v[y_reg];
                                format!(" @({},{}) planes={} VF={}", vx, vy, vm.display.active_planes, vm.state.v[0xF])
                            } else if is_plane {
                                format!(" -> plane {}", (opcode >> 8) & 0x0F)
                            } else if is_cls {
                                format!(" CLS (clearing planes={})", vm.display.active_planes)
                            } else if is_hires || is_lores {
                                format!(" MODE={}", if is_hires { "HIRES" } else { "LORES" })
                            } else if is_detailed {
                                // Show key registers during detailed logging
                                format!(" V0-VF=[{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X},{:02X}]",
                                    vm.state.v[0], vm.state.v[1], vm.state.v[2], vm.state.v[3],
                                    vm.state.v[4], vm.state.v[5], vm.state.v[6], vm.state.v[7],
                                    vm.state.v[8], vm.state.v[9], vm.state.v[10], vm.state.v[11],
                                    vm.state.v[12], vm.state.v[13], vm.state.v[14], vm.state.v[15])
                            } else {
                                String::new()
                            };
                            eprintln!(
                                "[{:6}] PC={:04X} OP={:04X} DT={:02X} ST={:02X} I={:04X}{}",
                                step, pc_before, opcode, dt_before, vm.state.st, vm.state.i, extra
                            );
                        }
                    }
                }
                Ok(StepOutcome::WaitForKey) => {
                    wait_for_key_count += 1;
                    if config.debug && wait_for_key_count == 1 {
                        eprintln!(
                            "[{:6}] WAIT_FOR_KEY at PC={:04X} DT={:02X}",
                            step, pc_before, dt_before
                        );
                    }
                    // VM is waiting for key, don't increment step counter
                    // but do process another frame to check for key presses
                    break;
                }
                Ok(StepOutcome::Halt) => {
                    if config.debug {
                        eprintln!("[{:6}] HALT at PC={:04X}", step, pc_before);
                    }
                    // Game ended
                    return Ok(GameSession {
                        inputs,
                        steps: step,
                        seed: config.seed,
                    });
                }
                Err(e) => return Err(format!("VM error at step {}: {}", step, e)),
            }
            step += 1;
        }

        // Debug: print frame summary
        if config.debug && step % 1000 < steps_per_frame as u64 {
            eprintln!(
                "Frame: step={} DT={} ST={} PC={:04X} keys={:04X}",
                step, vm.state.dt, vm.state.st, vm.state.pc, vm.key_mask()
            );
        }

        // Render display to buffer
        let (w, h) = vm.display.dimensions();
        if buffer.len() != w * h {
            buffer.resize(w * h, COLOR_OFF);
            window = Window::new(
                "CHIP-8 - Press ESC to finish and prove",
                w,
                h,
                WindowOptions {
                    scale: config.scale,
                    ..WindowOptions::default()
                },
            )
            .map_err(|e| format!("Failed to resize window: {}", e))?;
            window.set_target_fps(60);
        }

        for y in 0..h {
            for x in 0..w {
                let pixel = vm.display.get_pixel(x, y);
                buffer[y * w + x] = match pixel {
                    0 => COLOR_OFF,
                    1 => COLOR_PLANE0,
                    2 => COLOR_PLANE1,
                    3 => COLOR_BOTH,
                    _ => COLOR_OFF,
                };
            }
        }

        window
            .update_with_buffer(&buffer, w, h)
            .map_err(|e| format!("Failed to update window: {}", e))?;
    }

    Ok(GameSession {
        inputs,
        steps: step,
        seed: config.seed,
    })
}
