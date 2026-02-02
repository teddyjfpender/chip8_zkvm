//! Interactive UI for playing WORMS-8 games.
//!
//! This module provides a complete graphical interface for playing WORMS-8 games
//! using the [minifb](https://crates.io/crates/minifb) library for cross-platform
//! windowed display and keyboard input.
//!
//! # Quick Start
//!
//! Run from the command line:
//!
//! ```bash
//! # Default game (2 teams, 3 worms each)
//! cargo run --features ui -- play-worms8
//!
//! # Custom configuration
//! cargo run --features ui -- play-worms8 --teams 4 --worms 2 --seed 12345
//!
//! # With debug overlay
//! cargo run --features ui -- play-worms8 --debug
//! ```
//!
//! # Controls
//!
//! | Key          | Action                           |
//! |--------------|----------------------------------|
//! | ← / →        | Move worm left/right             |
//! | ↑ / ↓        | Aim up/down                      |
//! | Space        | Jump                             |
//! | Enter        | Fire (hold to charge power)      |
//! | Tab          | Next weapon                      |
//! | Backspace    | Previous weapon                  |
//! | Escape       | Quit game                        |
//!
//! # Game Flow
//!
//! 1. **Setup Phase**: Press Enter to start the game
//! 2. **Aiming Phase**: Move, aim, and fire your weapon
//! 3. **Firing Phase**: Watch your projectile fly
//! 4. **Resolving Phase**: Explosions settle, worms fall
//! 5. **Next Turn**: Control passes to the next team
//! 6. **Game Over**: When only one team remains
//!
//! # Display Elements
//!
//! The UI renders several visual elements:
//!
//! - **Terrain**: Procedurally generated destructible landscape
//! - **Worms**: Colored rectangles with health bars
//! - **Aim Indicator**: White line showing aim direction
//! - **Power Bar**: Green→Yellow→Red while charging fire
//! - **Wind Indicator**: Horizontal bar at top center
//! - **Turn Timer**: Yellow bar at top left
//! - **Team Indicator**: Colored block showing current team
//! - **Weapon Indicator**: Colored bar at bottom left
//!
//! # Programmatic Usage
//!
//! ```ignore
//! use chip8_stwo_vm::worms8_ui::{play_worms8, Worms8PlayConfig};
//! use minifb::Scale;
//!
//! let config = Worms8PlayConfig {
//!     num_teams: 2,
//!     worms_per_team: 3,
//!     seed: 0xDEADBEEF,
//!     scale: Scale::X2,  // 640×400 window
//!     debug: false,
//! };
//!
//! match play_worms8(config) {
//!     Ok(session) => {
//!         println!("Game lasted {} frames", session.frames);
//!         if let Some(winner) = session.winner {
//!             println!("Team {} wins!", winner);
//!         }
//!     }
//!     Err(e) => eprintln!("Game error: {}", e),
//! }
//! ```
//!
//! # Window Scaling
//!
//! The default window scale is 2× (640×400 pixels). Available scales:
//!
//! - `Scale::X1`: 320×200 (native resolution)
//! - `Scale::X2`: 640×400 (default)
//! - `Scale::X4`: 1280×800
//! - `Scale::X8`: 2560×1600
//!
//! # Debug Overlay
//!
//! When enabled (`--debug` flag), displays:
//!
//! - Alive worm count per team (colored dots)
//! - Additional game state information
//!
//! # Trace Recording and Dumping
//!
//! Game sessions can record full execution traces for benchmarking, profiling,
//! and zero-knowledge proof generation. This is useful for:
//!
//! - **Benchmarking**: Measure proving performance with real game traces
//! - **Profiling**: Analyze Stwo prover behavior with realistic workloads
//! - **Reproducibility**: Replay exact game sessions for debugging
//! - **ZK Proving**: Generate proofs of game outcomes
//!
//! ## Command Line Usage
//!
//! ```bash
//! # Dump trace to file for later benchmarking
//! cargo run --features "ui,stwo" -- play-worms8 --dump-trace game.trace
//!
//! # Generate proof directly after playing
//! cargo run --features "ui,stwo" -- play-worms8 --prove
//!
//! # Both dump and prove
//! cargo run --features "ui,stwo" -- play-worms8 --dump-trace game.trace --prove
//! ```
//!
//! ## Programmatic Usage
//!
//! ```ignore
//! use chip8_stwo_vm::worms8_ui::{play_worms8, Worms8PlayConfig};
//! use minifb::Scale;
//!
//! let config = Worms8PlayConfig {
//!     num_teams: 2,
//!     worms_per_team: 3,
//!     seed: 0xDEADBEEF,
//!     scale: Scale::X2,
//!     debug: false,
//!     record_trace: true,  // Enable trace recording
//! };
//!
//! let session = play_worms8(config).unwrap();
//!
//! // Access the recorded trace (requires stwo feature)
//! #[cfg(feature = "stwo")]
//! if let Some(trace) = session.trace {
//!     // Serialize for benchmarking
//!     let bytes = bincode::serialize(&trace).unwrap();
//!     std::fs::write("game.trace", bytes).unwrap();
//!
//!     // Or generate a proof directly
//!     let proof = prove_execution(&trace, &[]).unwrap();
//! }
//! ```
//!
//! ## Trace Contents
//!
//! Each recorded step includes:
//! - **State before**: Full VM state (registers, flags, PC)
//! - **Opcode**: Encoded game phase and input flags
//! - **Turn number**: For epoch-based incremental proving
//! - **State after**: Updated VM state
//!
//! This enables trustless verification of game results for tournaments
//! or competitive play.

use crate::worms8::display::{Display, HEIGHT, WIDTH};
use crate::worms8::game::{Game, GameInput, GamePhase};
use crate::worms8::weapons::WeaponType;

#[cfg(feature = "stwo")]
use crate::worms8::trace::{Trace as Worms8Trace, StepWitness};

use minifb::{Key, KeyRepeat, Scale, Window, WindowOptions};

/// Team colors for worm rendering.
const TEAM_COLORS: [u8; 4] = [176, 180, 184, 188];

/// Team names for display.
const TEAM_NAMES: [&str; 4] = ["RED", "BLUE", "GREEN", "YELLOW"];

// ============================================================================
// BITMAP FONT - Simple 4x5 pixel font for UI text
// ============================================================================

/// Simple bitmap font - 4 pixels wide, 5 pixels tall per character.
/// Each character is stored as 5 bytes (one per row), with bits for columns.
mod font {
    /// Get bitmap data for a character. Returns [row0, row1, row2, row3, row4].
    /// Each row is 4 bits wide (bits 3-0 = columns left to right).
    pub fn get_char(c: char) -> [u8; 5] {
        match c.to_ascii_uppercase() {
            'A' => [0b0110, 0b1001, 0b1111, 0b1001, 0b1001],
            'B' => [0b1110, 0b1001, 0b1110, 0b1001, 0b1110],
            'C' => [0b0111, 0b1000, 0b1000, 0b1000, 0b0111],
            'D' => [0b1110, 0b1001, 0b1001, 0b1001, 0b1110],
            'E' => [0b1111, 0b1000, 0b1110, 0b1000, 0b1111],
            'F' => [0b1111, 0b1000, 0b1110, 0b1000, 0b1000],
            'G' => [0b0111, 0b1000, 0b1011, 0b1001, 0b0110],
            'H' => [0b1001, 0b1001, 0b1111, 0b1001, 0b1001],
            'I' => [0b1110, 0b0100, 0b0100, 0b0100, 0b1110],
            'J' => [0b0001, 0b0001, 0b0001, 0b1001, 0b0110],
            'K' => [0b1001, 0b1010, 0b1100, 0b1010, 0b1001],
            'L' => [0b1000, 0b1000, 0b1000, 0b1000, 0b1111],
            'M' => [0b1001, 0b1111, 0b1111, 0b1001, 0b1001],
            'N' => [0b1001, 0b1101, 0b1011, 0b1001, 0b1001],
            'O' => [0b0110, 0b1001, 0b1001, 0b1001, 0b0110],
            'P' => [0b1110, 0b1001, 0b1110, 0b1000, 0b1000],
            'Q' => [0b0110, 0b1001, 0b1001, 0b1010, 0b0101],
            'R' => [0b1110, 0b1001, 0b1110, 0b1010, 0b1001],
            'S' => [0b0111, 0b1000, 0b0110, 0b0001, 0b1110],
            'T' => [0b1110, 0b0100, 0b0100, 0b0100, 0b0100],
            'U' => [0b1001, 0b1001, 0b1001, 0b1001, 0b0110],
            'V' => [0b1001, 0b1001, 0b1001, 0b0110, 0b0110],
            'W' => [0b1001, 0b1001, 0b1111, 0b1111, 0b1001],
            'X' => [0b1001, 0b1001, 0b0110, 0b1001, 0b1001],
            'Y' => [0b1001, 0b1001, 0b0110, 0b0100, 0b0100],
            'Z' => [0b1111, 0b0001, 0b0110, 0b1000, 0b1111],
            '0' => [0b0110, 0b1011, 0b1101, 0b1001, 0b0110],
            '1' => [0b0100, 0b1100, 0b0100, 0b0100, 0b1110],
            '2' => [0b0110, 0b1001, 0b0010, 0b0100, 0b1111],
            '3' => [0b1110, 0b0001, 0b0110, 0b0001, 0b1110],
            '4' => [0b1001, 0b1001, 0b1111, 0b0001, 0b0001],
            '5' => [0b1111, 0b1000, 0b1110, 0b0001, 0b1110],
            '6' => [0b0111, 0b1000, 0b1110, 0b1001, 0b0110],
            '7' => [0b1111, 0b0001, 0b0010, 0b0100, 0b0100],
            '8' => [0b0110, 0b1001, 0b0110, 0b1001, 0b0110],
            '9' => [0b0110, 0b1001, 0b0111, 0b0001, 0b0110],
            ':' => [0b0000, 0b0100, 0b0000, 0b0100, 0b0000],
            ' ' => [0b0000, 0b0000, 0b0000, 0b0000, 0b0000],
            '-' => [0b0000, 0b0000, 0b1111, 0b0000, 0b0000],
            '>' => [0b1000, 0b0100, 0b0010, 0b0100, 0b1000],
            '<' => [0b0010, 0b0100, 0b1000, 0b0100, 0b0010],
            '!' => [0b0100, 0b0100, 0b0100, 0b0000, 0b0100],
            '.' => [0b0000, 0b0000, 0b0000, 0b0000, 0b0100],
            '#' => [0b1010, 0b1111, 0b1010, 0b1111, 0b1010],
            _ => [0b1111, 0b1001, 0b1001, 0b1001, 0b1111], // Unknown = box
        }
    }
}

/// Draw a single character at the given position.
fn draw_char(display: &mut Display, x: u16, y: u16, c: char, color: u8) {
    let bitmap = font::get_char(c);
    for (row, &bits) in bitmap.iter().enumerate() {
        for col in 0..4 {
            if bits & (0b1000 >> col) != 0 {
                let px = x + col;
                let py = y + row as u16;
                if (px as usize) < WIDTH && (py as usize) < HEIGHT {
                    display.set_pixel(px, py, color);
                }
            }
        }
    }
}

/// Draw a string at the given position. Returns width of drawn text.
fn draw_text(display: &mut Display, x: u16, y: u16, text: &str, color: u8) -> u16 {
    let mut offset = 0u16;
    for c in text.chars() {
        draw_char(display, x + offset, y, c, color);
        offset += 5; // 4 pixels + 1 pixel spacing
    }
    offset
}

/// Draw text with a background box.
fn draw_text_box(display: &mut Display, x: u16, y: u16, text: &str, fg: u8, bg: u8) {
    let width = text.len() as u16 * 5 + 2;
    let height = 7u16;

    // Draw background
    for dy in 0..height {
        for dx in 0..width {
            if x + dx < WIDTH as u16 && y + dy < HEIGHT as u16 {
                display.set_pixel(x + dx, y + dy, bg);
            }
        }
    }

    // Draw text
    draw_text(display, x + 1, y + 1, text, fg);
}

/// Get the display name for a weapon.
fn weapon_name(weapon: WeaponType) -> &'static str {
    match weapon {
        WeaponType::Bazooka => "BAZOOKA",
        WeaponType::Grenade => "GRENADE",
        WeaponType::Dynamite => "DYNAMITE",
        WeaponType::ClusterBomb => "CLUSTER",
        WeaponType::Shotgun => "SHOTGUN",
        WeaponType::Uzi => "UZI",
        WeaponType::AirStrike => "AIRSTRIKE",
        WeaponType::Blowtorch => "BLOWTORCH",
        WeaponType::Drill => "DRILL",
        WeaponType::Teleport => "TELEPORT",
    }
}

/// Keyboard mapping for WORMS-8.
/// Arrow keys for movement/aim, Space for jump, Enter for fire.
#[derive(Clone, Copy, Debug)]
struct KeyMap {
    left: Key,
    right: Key,
    aim_up: Key,
    aim_down: Key,
    jump: Key,
    fire: Key,
    next_weapon: Key,
    prev_weapon: Key,
    start: Key,
}

impl Default for KeyMap {
    fn default() -> Self {
        Self {
            left: Key::Left,
            right: Key::Right,
            aim_up: Key::Up,
            aim_down: Key::Down,
            jump: Key::Space,
            fire: Key::Enter,
            next_weapon: Key::Tab,
            prev_weapon: Key::Backspace,
            start: Key::Enter,
        }
    }
}

/// Configuration for interactive play.
///
/// # Example
///
/// ```ignore
/// let config = Worms8PlayConfig {
///     num_teams: 2,
///     worms_per_team: 3,
///     seed: 0xDEADBEEF,
///     scale: Scale::X2,
///     debug: false,
///     record_trace: true,  // Enable for benchmarking/proving
/// };
/// ```
#[derive(Clone)]
pub struct Worms8PlayConfig {
    /// Number of teams (2-4).
    pub num_teams: u8,
    /// Worms per team (1-5).
    pub worms_per_team: u8,
    /// Random seed for deterministic terrain generation and game logic.
    pub seed: u32,
    /// Window scale factor (X1=320x200, X2=640x400, etc.).
    pub scale: Scale,
    /// Enable debug overlay showing worm counts and game state.
    pub debug: bool,
    /// Record full execution trace for proving/benchmarking.
    ///
    /// When enabled, the game loop records a [`StepWitness`] for each frame,
    /// capturing the full VM state before and after each step. This enables:
    ///
    /// - **Trace dumping**: Save traces to files for benchmarking Stwo prover
    /// - **ZK proving**: Generate proofs of game outcomes
    /// - **Epoch proving**: Support incremental proving with turn boundaries
    ///
    /// Requires the `stwo` feature to be enabled.
    ///
    /// [`StepWitness`]: crate::worms8::trace::StepWitness
    pub record_trace: bool,
}

impl Default for Worms8PlayConfig {
    fn default() -> Self {
        Self {
            num_teams: 2,
            worms_per_team: 3,
            seed: 0xDEADBEEF,
            scale: Scale::X2,
            debug: false,
            record_trace: false,
        }
    }
}

/// Result of a game session.
///
/// Contains game outcome and optionally the full execution trace for
/// benchmarking, proving, or replay.
///
/// # Example
///
/// ```ignore
/// let session = play_worms8(config)?;
///
/// println!("Game lasted {} frames", session.frames);
/// if let Some(winner) = session.winner {
///     println!("Team {} wins!", winner + 1);
/// }
///
/// // Access trace for proving (requires stwo feature)
/// #[cfg(feature = "stwo")]
/// if let Some(trace) = &session.trace {
///     println!("Recorded {} steps", trace.steps.len());
/// }
/// ```
pub struct Worms8Session {
    /// Total frames played during the game session.
    pub frames: u64,
    /// Winning team index (0-3), or None if game ended early/draw.
    pub winner: Option<u8>,
    /// Random seed used for this game (enables deterministic replay).
    pub seed: u32,
    /// Snapshot of final game state (phase, team, worm positions).
    pub final_state: GameSnapshot,
    /// Full execution trace for ZK proving and benchmarking.
    ///
    /// Present only when:
    /// 1. The `stwo` feature is enabled, AND
    /// 2. `record_trace` was set to `true` in the config
    ///
    /// The trace can be:
    /// - Serialized with bincode for benchmarking (`--dump-trace`)
    /// - Passed directly to `prove_execution()` for ZK proving
    ///
    /// Each step contains the VM state, opcode, and turn number,
    /// enabling epoch-based incremental proving.
    #[cfg(feature = "stwo")]
    pub trace: Option<Worms8Trace>,
}

/// Snapshot of game state for replay.
#[derive(Clone)]
pub struct GameSnapshot {
    pub phase: GamePhase,
    pub current_team: u8,
    pub turn_number: u32,
    pub worm_positions: Vec<(i16, i16, u8, u8)>, // x, y, health, aim
}

/// Play WORMS-8 interactively.
///
/// Returns a session containing game results.
pub fn play_worms8(config: Worms8PlayConfig) -> Result<Worms8Session, String> {
    let mut window = Window::new(
        "WORMS-8 - Press ESC to quit",
        WIDTH,
        HEIGHT,
        WindowOptions {
            scale: config.scale,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("Failed to create window: {}", e))?;

    window.set_target_fps(60);

    // Create game
    let mut game = Game::new(config.num_teams, config.worms_per_team, config.seed);

    // Create display buffer
    let mut display = Display::new();

    // Initialize trace recording if enabled
    #[cfg(feature = "stwo")]
    let mut trace = if config.record_trace {
        use crate::worms8::state::Worms8State;
        use blake2::{Blake2s256, Digest};

        let mut hasher = Blake2s256::new();
        hasher.update(b"WORMS8_GAME_TRACE");
        hasher.update(&config.seed.to_le_bytes());
        hasher.update(&config.num_teams.to_le_bytes());
        hasher.update(&config.worms_per_team.to_le_bytes());
        let rom_hash: [u8; 32] = hasher.finalize().into();

        let initial_state = Worms8State::default();
        Some(Worms8Trace::new(config.seed, rom_hash, initial_state))
    } else {
        None
    };

    let keymap = KeyMap::default();
    let mut frames: u64 = 0;
    let mut fire_held = false;

    // Main game loop
    while window.is_open() && !window.is_key_down(Key::Escape) {
        // Handle input
        handle_input(&mut game, &window, &keymap, &mut fire_held);

        // Record state before update (for trace)
        #[cfg(feature = "stwo")]
        let state_before = if trace.is_some() {
            Some(game_state_to_vm_state(&game, frames))
        } else {
            None
        };

        // Update game state
        game.update();

        // Record step to trace
        #[cfg(feature = "stwo")]
        if let (Some(ref mut t), Some(state_before)) = (&mut trace, state_before) {
            let mut witness = StepWitness::with_state(frames, state_before);
            // Encode game phase and input as opcode for trace purposes
            witness.opcode = encode_game_step(&game, fire_held);
            witness.turn_number = game.turn_number;

            let state_after = game_state_to_vm_state(&game, frames + 1);
            t.add_step(witness, state_after);
        }

        // Render
        render_game(&game, &mut display, config.debug);

        // Update window
        let buffer = display.to_u32_buffer();
        window
            .update_with_buffer(&buffer, WIDTH, HEIGHT)
            .map_err(|e| format!("Failed to update window: {}", e))?;

        frames += 1;

        // Check for game over
        if game.is_game_over() {
            // Show game over screen for a bit
            for _ in 0..180 {
                render_game_over(&game, &mut display);
                let buffer = display.to_u32_buffer();
                let _ = window.update_with_buffer(&buffer, WIDTH, HEIGHT);
                if window.is_key_down(Key::Escape) || window.is_key_down(Key::Enter) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
            break;
        }
    }

    // Finalize trace
    #[cfg(feature = "stwo")]
    if let Some(ref mut t) = trace {
        let final_state = game_state_to_vm_state(&game, frames);
        t.finalize(final_state, frames, game.winner);
    }

    // Create snapshot
    let snapshot = GameSnapshot {
        phase: game.phase,
        current_team: game.current_team,
        turn_number: game.turn_number,
        worm_positions: game.worms.worms.iter()
            .map(|w| (w.x, w.y, w.health, w.aim_angle))
            .collect(),
    };

    Ok(Worms8Session {
        frames,
        winner: game.winner,
        seed: config.seed,
        final_state: snapshot,
        #[cfg(feature = "stwo")]
        trace,
    })
}

/// Convert game state to VM state for trace recording.
#[cfg(feature = "stwo")]
fn game_state_to_vm_state(game: &Game, frame: u64) -> crate::worms8::state::Worms8State {
    use crate::worms8::state::Worms8State;

    let mut state = Worms8State::default();

    // Encode game state into VM registers
    state.pc = (0x200 + (frame * 2) as u32) & 0xFFFF; // Simulated PC
    state.v[0] = game.current_team;
    state.v[1] = game.phase as u8;
    state.v[2] = (game.turn_number & 0xFF) as u8;
    state.v[3] = ((game.turn_number >> 8) & 0xFF) as u8;
    state.v[4] = game.fire_power;
    state.v[5] = game.selected_weapon as u8;
    state.v[6] = if game.charging { 1 } else { 0 };

    // Encode active worm position
    if let Some(worm) = game.active_worm() {
        state.x[0] = worm.x as u16;
        state.x[1] = worm.y as u16;
        state.v[7] = worm.health;
        state.v[8] = worm.aim_angle;
    }

    // Encode projectile count and wind
    state.v[9] = game.projectiles.projectiles.iter().filter(|p| p.active).count() as u8;
    state.acc = (game.wind() as i16 as u16).wrapping_add(128);

    state
}

/// Encode a game step as an opcode for trace purposes.
#[cfg(feature = "stwo")]
fn encode_game_step(game: &Game, fire_held: bool) -> u16 {
    // Encode phase in high byte, flags in low byte
    let phase_byte = (game.phase as u8) << 4;
    let flags_byte = if fire_held { 0x01 } else { 0x00 }
        | if game.charging { 0x02 } else { 0x00 };
    ((phase_byte as u16) << 8) | (flags_byte as u16)
}

/// Handle keyboard input.
fn handle_input(game: &mut Game, window: &Window, keymap: &KeyMap, fire_held: &mut bool) {
    // Movement (continuous while held)
    if window.is_key_down(keymap.left) {
        game.handle_input(GameInput::Left);
    }
    if window.is_key_down(keymap.right) {
        game.handle_input(GameInput::Right);
    }

    // Aiming (continuous while held)
    if window.is_key_down(keymap.aim_up) {
        game.handle_input(GameInput::AimUp);
    }
    if window.is_key_down(keymap.aim_down) {
        game.handle_input(GameInput::AimDown);
    }

    // Jump (single press)
    if window.is_key_pressed(keymap.jump, KeyRepeat::No) {
        game.handle_input(GameInput::Jump);
    }

    // Fire (press and release)
    let fire_down = window.is_key_down(keymap.fire);
    if fire_down && !*fire_held {
        game.handle_input(GameInput::Fire);
        *fire_held = true;
    } else if !fire_down && *fire_held {
        game.release_fire();
        *fire_held = false;
    }

    // Weapon selection
    if window.is_key_pressed(keymap.next_weapon, KeyRepeat::No) {
        game.handle_input(GameInput::NextWeapon);
    }
    if window.is_key_pressed(keymap.prev_weapon, KeyRepeat::No) {
        game.handle_input(GameInput::PrevWeapon);
    }

    // Start game
    if window.is_key_pressed(keymap.start, KeyRepeat::No) {
        game.handle_input(GameInput::Start);
    }
}

/// Render the complete game state.
fn render_game(game: &Game, display: &mut Display, debug: bool) {
    // Clear and render terrain
    game.terrain.render(display);

    // Render worms
    render_worms(game, display);

    // Render projectiles
    render_projectiles(game, display);

    // Render UI overlay
    render_ui(game, display);

    // Debug overlay
    if debug {
        render_debug(game, display);
    }
}

/// Render all worms.
fn render_worms(game: &Game, display: &mut Display) {
    for worm in &game.worms.worms {
        if !worm.is_alive() {
            continue;
        }

        let color = TEAM_COLORS[worm.team as usize % 4];
        let is_active = game.phase == GamePhase::Aiming
            && worm.team == game.current_team
            && game.active_worm().map_or(false, |w| w.x == worm.x && w.y == worm.y);

        // Draw worm body (simple rectangle for now)
        let (x, y) = (worm.x, worm.y);
        let w = 6i16;
        let h = 8i16;

        for dy in 0..h {
            for dx in 0..w {
                let px = x + dx - w / 2;
                let py = y + dy - h;
                if px >= 0 && py >= 0 && (px as usize) < WIDTH && (py as usize) < HEIGHT {
                    display.set_pixel(px as u16, py as u16, color);
                }
            }
        }

        // Draw aim indicator for active worm
        if is_active {
            let angle_rad = (worm.aim_angle as f32) * std::f32::consts::PI / 128.0;
            let dx = (angle_rad.cos() * 15.0) as i16;
            let dy = (angle_rad.sin() * 15.0) as i16;

            let cx = x;
            let cy = y - h / 2;
            let tx = cx + dx * worm.facing.dx() as i16;
            let ty = cy - dy; // Y is inverted

            display.line(cx, cy, tx, ty, 15); // White line

            // Power indicator when charging
            if game.charging {
                let power_len = (game.fire_power as i16) / 5;
                for i in 0..power_len {
                    let px = cx + (i + 2) * worm.facing.dx() as i16;
                    if px >= 0 && (px as usize) < WIDTH && cy >= 0 && (cy as usize) < HEIGHT {
                        display.set_pixel(px as u16, cy as u16, 14); // Yellow
                    }
                }
            }
        }

        // Health bar above worm
        let bar_y = y - h - 3;
        let bar_width = 10i16;
        let health_width = (worm.health as i16 * bar_width) / 100;

        // Check both bounds to prevent overflow when casting to u16
        if bar_y >= 0 && (bar_y as usize) < HEIGHT {
            for dx in 0..bar_width {
                let px = x + dx - bar_width / 2;
                if px >= 0 && (px as usize) < WIDTH {
                    let c = if dx < health_width { 10 } else { 4 }; // Green or red
                    display.set_pixel(px as u16, bar_y as u16, c);
                }
            }
        }
    }
}

/// Render projectiles and tracers.
fn render_projectiles(game: &Game, display: &mut Display) {
    // Render tracers (hitscan weapon trails)
    for tracer in &game.projectiles.tracers {
        let color = match tracer.weapon {
            WeaponType::Shotgun => 14, // Yellow for shotgun
            WeaponType::Uzi => 15,     // White for uzi
            _ => 15,
        };

        // Draw line from start to end using Bresenham
        let mut x = tracer.x1 as i32;
        let mut y = tracer.y1 as i32;
        let x2 = tracer.x2 as i32;
        let y2 = tracer.y2 as i32;

        let dx = (x2 - x).abs();
        let dy = -(y2 - y).abs();
        let sx = if x < x2 { 1 } else { -1 };
        let sy = if y < y2 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            if x >= 0 && y >= 0 && (x as usize) < WIDTH && (y as usize) < HEIGHT {
                display.set_pixel(x as u16, y as u16, color);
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
    }

    // Render projectiles
    for proj in &game.projectiles.projectiles {
        if !proj.active {
            continue;
        }

        let (px, py) = proj.pixel_pos();
        if px >= 0 && py >= 0 && (px as usize) < WIDTH && (py as usize) < HEIGHT {
            // Draw projectile as a small circle
            let color = match proj.weapon {
                WeaponType::Bazooka => 12,      // Light red
                WeaponType::Grenade => 10,     // Light green
                WeaponType::Dynamite => 14,    // Yellow
                WeaponType::ClusterBomb => 13, // Magenta
                _ => 15,                       // White
            };

            display.set_pixel(px as u16, py as u16, color);
            // Draw a small cross
            if px > 0 {
                display.set_pixel((px - 1) as u16, py as u16, color);
            }
            if (px as usize) < WIDTH - 1 {
                display.set_pixel((px + 1) as u16, py as u16, color);
            }
            if py > 0 {
                display.set_pixel(px as u16, (py - 1) as u16, color);
            }
            if (py as usize) < HEIGHT - 1 {
                display.set_pixel(px as u16, (py + 1) as u16, color);
            }
        }
    }
}

/// Render UI overlay (turn info, weapon, timer, wind).
fn render_ui(game: &Game, display: &mut Display) {
    let team_color = TEAM_COLORS[game.current_team as usize % 4];
    let team_name = TEAM_NAMES[game.current_team as usize % 4];

    // ========================================================================
    // TOP BAR - Team, Phase, Turn Number, Timer
    // ========================================================================

    // Background bar at top
    for x in 0..WIDTH as u16 {
        for y in 0..10 {
            display.set_pixel(x, y, 0); // Black background
        }
    }

    // Team indicator with name (top left)
    draw_text(display, 2, 2, team_name, team_color);

    // Phase text (after team name)
    let phase_text = match game.phase {
        GamePhase::Setup => "PRESS ENTER",
        GamePhase::Aiming => "AIM",
        GamePhase::Firing => "FIRING!",
        GamePhase::Resolving => "...",
        GamePhase::NextTurn => "NEXT",
        GamePhase::GameOver => "GAME OVER",
    };
    draw_text(display, 40, 2, phase_text, 15); // White

    // Turn number (center-ish)
    let turn_str = format!("TURN:{}", game.turn_number);
    draw_text(display, 100, 2, &turn_str, 7); // Light gray

    // Turn timer bar (right side of top bar)
    let timer_max = 45u16;
    let timer_current = game.turn_seconds() as u16;
    let timer_width = ((timer_current as usize * 50) / timer_max as usize).min(50);
    let timer_x_start = 260u16;
    for x in 0..50 {
        let color = if x < timer_width { 14 } else { 8 }; // Yellow filled, dark gray unfilled
        display.set_pixel(timer_x_start + x as u16, 3, color);
        display.set_pixel(timer_x_start + x as u16, 4, color);
        display.set_pixel(timer_x_start + x as u16, 5, color);
    }

    // ========================================================================
    // WIND INDICATOR (center top, below top bar)
    // ========================================================================

    let wind = game.wind();
    let wind_center = 160i16;

    // Wind label
    draw_text(display, 140, 12, "WIND", 7);

    // Wind bar
    let wind_length = (wind.abs() as i16).min(25);
    if wind < 0 {
        // Left wind - draw left arrow and bar
        for i in 0..wind_length {
            display.set_pixel((wind_center - i - 1) as u16, 14, 9); // Blue
        }
        if wind != 0 {
            draw_char(display, (wind_center - wind_length - 5) as u16, 12, '<', 9);
        }
    } else if wind > 0 {
        // Right wind - draw bar and right arrow
        for i in 0..wind_length {
            display.set_pixel((wind_center + i) as u16, 14, 12); // Red
        }
        if wind != 0 {
            draw_char(display, (wind_center + wind_length + 1) as u16, 12, '>', 12);
        }
    }
    // Center mark
    display.set_pixel(wind_center as u16, 13, 15);
    display.set_pixel(wind_center as u16, 14, 15);
    display.set_pixel(wind_center as u16, 15, 15);

    // ========================================================================
    // BOTTOM BAR - Weapon, Angle, Power
    // ========================================================================

    // Bottom bar height and padding
    let bar_height = 16u16;
    let bar_top = (HEIGHT as u16) - bar_height;
    let row1_y = bar_top + 2;  // First row of text (2px padding from top)
    let row2_y = bar_top + 9;  // Second row of text

    // Background bar at bottom
    for x in 0..WIDTH as u16 {
        for y in 0..bar_height {
            display.set_pixel(x, bar_top + y, 0);
        }
    }

    // Weapon name with colored indicator
    let weapon_color = match game.selected_weapon {
        WeaponType::Bazooka => 12,
        WeaponType::Grenade => 10,
        WeaponType::Dynamite => 14,
        WeaponType::ClusterBomb => 13,
        WeaponType::Shotgun => 7,
        WeaponType::Uzi => 8,
        WeaponType::AirStrike => 9,
        WeaponType::Blowtorch => 6,
        WeaponType::Drill => 8,
        WeaponType::Teleport => 11,
    };

    // Weapon indicator square
    for y in 0..7 {
        for x in 0..7 {
            display.set_pixel(2 + x, row1_y + y as u16, weapon_color);
        }
    }

    // Weapon name with ammo count
    let weapon_str = weapon_name(game.selected_weapon);
    let name_end = draw_text(display, 12, row1_y, weapon_str, 15);

    // Show ammo count (or infinity symbol for unlimited)
    let ammo_str = match game.current_weapon_ammo() {
        None => " INF".to_string(),
        Some(count) => format!(" x{}", count),
    };
    let ammo_color = if game.can_fire_weapon() { 15 } else { 4 }; // White or dark red if empty
    draw_text(display, name_end + 2, row1_y, &ammo_str, ammo_color);

    // Navigation hints
    draw_text(display, 12, row2_y, "<TAB  BKSP>", 8);

    // Angle and Power (when active worm exists)
    if let Some(worm) = game.active_worm() {
        // Angle display (0-255 maps to 0-360 degrees)
        let angle_degrees = (worm.aim_angle as u16 * 360) / 256;
        let angle_str = format!("ANG:{}d", angle_degrees);
        draw_text(display, 80, row1_y, &angle_str, 15);

        // Power display and bar (only when charging or recently fired)
        if game.charging || game.phase == GamePhase::Firing {
            let power_str = format!("PWR:{}", game.fire_power);
            draw_text(display, 80, row2_y, &power_str, 14);

            // Power bar - shorter to avoid overlap (50 pixels instead of 100)
            let power_x_start = 130u16;
            let power_max_width = 50u16;
            let power_width = ((game.fire_power as u16) * power_max_width) / 100;
            for x in 0..power_max_width {
                let color = if x < power_width {
                    if x < 17 { 10 } else if x < 34 { 14 } else { 12 }
                } else {
                    8 // Dark gray unfilled
                };
                display.set_pixel(power_x_start + x, row2_y, color);
                display.set_pixel(power_x_start + x, row2_y + 1, color);
                display.set_pixel(power_x_start + x, row2_y + 2, color);
            }
        }
    }

    // Controls hint (right side) - moved further right to avoid any overlap
    draw_text(display, 200, row1_y, "ARROWS:AIM", 8);
    draw_text(display, 200, row2_y, "ENTER:FIRE", 8);

    // ========================================================================
    // PHASE-SPECIFIC OVERLAYS
    // ========================================================================

    if game.phase == GamePhase::Setup {
        // Large "PRESS ENTER TO START" overlay
        draw_text_box(display, 80, 90, "PRESS ENTER TO START", 15, 0);
    }
}

/// Render debug overlay.
fn render_debug(game: &Game, display: &mut Display) {
    // Debug panel background (right side)
    for y in 20..80 {
        for x in 240..WIDTH as u16 {
            display.set_pixel(x, y, 0);
        }
    }

    // Title
    draw_text(display, 242, 22, "DEBUG", 15);

    // Show worm count per team
    for team in 0..game.worms.num_teams {
        let alive = game.worms.alive_count(team);
        let total = game.worms.worms.iter().filter(|w| w.team == team).count();
        let y = 30 + team as u16 * 10;
        let color = TEAM_COLORS[team as usize % 4];

        // Team name
        let name = TEAM_NAMES[team as usize % 4];
        draw_text(display, 242, y, name, color);

        // Alive count
        let count_str = format!("{}:{}", alive, total);
        draw_text(display, 280, y, &count_str, 7);
    }

    // Active projectiles
    let proj_count = game.projectiles.projectiles.iter().filter(|p| p.active).count();
    let proj_str = format!("PROJ:{}", proj_count);
    draw_text(display, 242, 70, &proj_str, 7);
}

/// Render game over screen.
fn render_game_over(game: &Game, display: &mut Display) {
    // Darken the screen
    game.terrain.render(display);

    // Dark overlay box
    for y in 60..140 {
        for x in 60..260 {
            display.set_pixel(x, y, 0); // Black box
        }
    }

    // Border
    for x in 60..260 {
        display.set_pixel(x, 60, 15);
        display.set_pixel(x, 139, 15);
    }
    for y in 60..140 {
        display.set_pixel(60, y, 15);
        display.set_pixel(259, y, 15);
    }

    // "GAME OVER" title
    draw_text(display, 120, 70, "GAME OVER", 15);

    // Winner display
    if let Some(winner) = game.winner {
        let color = TEAM_COLORS[winner as usize % 4];
        let name = TEAM_NAMES[winner as usize % 4];

        // Winner text
        draw_text(display, 100, 90, "WINNER:", 7);
        draw_text(display, 145, 90, name, color);
        draw_text(display, 145 + (name.len() as u16 * 5), 90, "TEAM", color);

        // Colored victory bar
        for x in 100..220 {
            display.set_pixel(x, 105, color);
            display.set_pixel(x, 106, color);
        }
    } else {
        draw_text(display, 110, 90, "DRAW - NO WINNER", 7);
    }

    // Turn count
    let turns_str = format!("TURNS:{}", game.turn_number);
    draw_text(display, 110, 115, &turns_str, 7);

    // Exit hint
    draw_text(display, 90, 125, "PRESS ESC OR ENTER", 8);
}

/// Generate a provable trace from a game session.
///
/// Note: This is a simplified trace that captures game states
/// rather than individual VM instructions.
///
/// Only available when the `stwo` feature is enabled.
#[cfg(feature = "stwo")]
pub fn generate_game_trace(game: &Game) -> Worms8Trace {
    use crate::worms8::state::Worms8State;
    use blake2::{Blake2s256, Digest};

    // Create ROM hash (empty for pure game mode)
    let mut hasher = Blake2s256::new();
    hasher.update(b"WORMS8_GAME");
    hasher.update(&game.seed.to_le_bytes());
    let rom_hash: [u8; 32] = hasher.finalize().into();

    let initial_state = Worms8State::default();
    let mut trace = Worms8Trace::new(game.seed, rom_hash, initial_state.clone());

    // Add a single step representing the game outcome
    let mut witness = StepWitness::with_state(0, initial_state.clone());
    witness.opcode = 0x0000; // NOP

    let mut final_state = initial_state;
    final_state.v[0] = game.winner.unwrap_or(0xFF);
    final_state.v[1] = game.turn_number as u8;

    trace.add_step(witness, final_state.clone());
    trace.finalize(final_state, 1, game.winner);

    trace
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Worms8PlayConfig::default();
        assert_eq!(config.num_teams, 2);
        assert_eq!(config.worms_per_team, 3);
    }

    #[test]
    fn test_game_snapshot() {
        let game = Game::new(2, 2, 12345);
        let snapshot = GameSnapshot {
            phase: game.phase,
            current_team: game.current_team,
            turn_number: game.turn_number,
            worm_positions: game.worms.worms.iter()
                .map(|w| (w.x, w.y, w.health, w.aim_angle))
                .collect(),
        };

        assert_eq!(snapshot.worm_positions.len(), 4);
    }
}
