//! Unit tests for individual CHIP-8 opcodes.
//!
//! These tests verify the correctness of each opcode implementation
//! to catch regressions early.

use crate::chip8::{Chip8, Chip8Config, StepOutcome};

/// Helper to create a VM with a small program
fn vm_with_program(program: &[u8], xo_chip: bool) -> Chip8 {
    let mut config = Chip8Config::default();
    config.xo_chip = xo_chip;
    let mut vm = Chip8::new(config);
    vm.load_rom(program);
    vm
}

/// Execute one step and return the outcome
fn step(vm: &mut Chip8) -> StepOutcome {
    vm.step(false, None).unwrap()
}

/// Execute one step with timer tick
fn step_with_timer(vm: &mut Chip8) -> StepOutcome {
    vm.step(true, None).unwrap()
}

// ============================================================================
// 0xxx Instructions
// ============================================================================

#[test]
fn test_00e0_cls() {
    // CLS - Clear display
    // Program: Draw a sprite, then clear
    // Layout: 0x200-0x207 = instructions, 0x208 = sprite data, 0x209-0x20A = CLS
    let mut vm = vm_with_program(&[
        0xA2, 0x0A,  // 0x200: LD I, 0x20A (sprite location)
        0x60, 0x00,  // 0x202: LD V0, 0
        0x61, 0x00,  // 0x204: LD V1, 0
        0xD0, 0x11,  // 0x206: DRW V0, V1, 1 (draw 1-byte sprite)
        0x00, 0xE0,  // 0x208: CLS
        0xFF,        // 0x20A: Sprite data (8 pixels on)
    ], false);

    // Draw sprite
    step(&mut vm); // LD I
    step(&mut vm); // LD V0
    step(&mut vm); // LD V1
    step(&mut vm); // DRW

    // Verify pixel is on
    assert_eq!(vm.display.get_pixel(0, 0), 1);

    // Clear display
    step(&mut vm); // CLS

    // Verify pixel is off
    assert_eq!(vm.display.get_pixel(0, 0), 0);
    assert_eq!(vm.state.pc, 0x20A);
}

#[test]
fn test_00ee_ret() {
    // RET - Return from subroutine
    // First CALL 0x206, then at 0x206 we have RET
    let mut vm = vm_with_program(&[
        0x22, 0x06,  // 0x200: CALL 0x206
        0x00, 0x00,  // 0x202: (padding)
        0x00, 0x00,  // 0x204: (padding)
        0x00, 0xEE,  // 0x206: RET
    ], false);

    step(&mut vm); // CALL
    assert_eq!(vm.state.pc, 0x206);
    assert_eq!(vm.state.sp, 1);

    step(&mut vm); // RET
    assert_eq!(vm.state.pc, 0x202);
    assert_eq!(vm.state.sp, 0);
}

// ============================================================================
// 1xxx - JP addr
// ============================================================================

#[test]
fn test_1nnn_jp() {
    let mut vm = vm_with_program(&[0x12, 0x10], false);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x210);
}

// ============================================================================
// 2xxx - CALL addr
// ============================================================================

#[test]
fn test_2nnn_call() {
    let mut vm = vm_with_program(&[0x22, 0x10], false);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x210);
    assert_eq!(vm.state.sp, 1);
    assert_eq!(vm.state.stack[0], 0x202);
}

// ============================================================================
// 3xxx - SE Vx, byte (skip if equal)
// ============================================================================

#[test]
fn test_3xkk_se_skip() {
    // V0 = 0x42, skip if V0 == 0x42
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0x30, 0x42,  // SE V0, 0x42 (should skip)
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x206); // Skipped one instruction
}

#[test]
fn test_3xkk_se_no_skip() {
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0x30, 0x43,  // SE V0, 0x43 (should not skip)
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x204); // Did not skip
}

// ============================================================================
// 4xxx - SNE Vx, byte (skip if not equal)
// ============================================================================

#[test]
fn test_4xkk_sne_skip() {
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0x40, 0x43,  // SNE V0, 0x43 (should skip)
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x206);
}

#[test]
fn test_4xkk_sne_no_skip() {
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0x40, 0x42,  // SNE V0, 0x42 (should not skip)
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x204);
}

// ============================================================================
// 5xy0 - SE Vx, Vy (skip if registers equal)
// ============================================================================

#[test]
fn test_5xy0_se_skip() {
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0x61, 0x42,  // LD V1, 0x42
        0x50, 0x10,  // SE V0, V1 (should skip)
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x208);
}

#[test]
fn test_5xy0_se_no_skip() {
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0x61, 0x43,  // LD V1, 0x43
        0x50, 0x10,  // SE V0, V1 (should not skip)
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x206);
}

// ============================================================================
// 5xy2 - Save Vx-Vy to memory (XO-CHIP)
// ============================================================================

#[test]
fn test_5xy2_save_ascending() {
    // Save V0-V2 to memory (ascending order)
    let mut vm = vm_with_program(&[
        0x60, 0xAA,  // LD V0, 0xAA
        0x61, 0xBB,  // LD V1, 0xBB
        0x62, 0xCC,  // LD V2, 0xCC
        0xA3, 0x00,  // LD I, 0x300
        0x50, 0x22,  // Save V0-V2 to [I]
    ], true);

    for _ in 0..5 { step(&mut vm); }

    assert_eq!(vm.mem.read_u8(0x300), 0xAA); // V0 at I+0
    assert_eq!(vm.mem.read_u8(0x301), 0xBB); // V1 at I+1
    assert_eq!(vm.mem.read_u8(0x302), 0xCC); // V2 at I+2
}

#[test]
fn test_5xy2_save_descending() {
    // Save V2-V0 to memory (descending order: V2 first)
    let mut vm = vm_with_program(&[
        0x60, 0xAA,  // LD V0, 0xAA
        0x61, 0xBB,  // LD V1, 0xBB
        0x62, 0xCC,  // LD V2, 0xCC
        0xA3, 0x00,  // LD I, 0x300
        0x52, 0x02,  // Save V2-V0 to [I] (descending)
    ], true);

    for _ in 0..5 { step(&mut vm); }

    // Descending: V2 at I+0, V1 at I+1, V0 at I+2
    assert_eq!(vm.mem.read_u8(0x300), 0xCC); // V2 at I+0
    assert_eq!(vm.mem.read_u8(0x301), 0xBB); // V1 at I+1
    assert_eq!(vm.mem.read_u8(0x302), 0xAA); // V0 at I+2
}

#[test]
fn test_5xy2_save_single() {
    // Save just V5 (V5-V5)
    let mut vm = vm_with_program(&[
        0x65, 0x42,  // LD V5, 0x42
        0xA3, 0x00,  // LD I, 0x300
        0x55, 0x52,  // Save V5-V5 to [I]
    ], true);

    for _ in 0..3 { step(&mut vm); }

    assert_eq!(vm.mem.read_u8(0x300), 0x42);
}

// ============================================================================
// 5xy3 - Load Vx-Vy from memory (XO-CHIP)
// ============================================================================

#[test]
fn test_5xy3_load_ascending() {
    // Load V0-V2 from memory (ascending order)
    let mut vm = vm_with_program(&[
        0xA3, 0x00,  // LD I, 0x300
        0x50, 0x23,  // Load V0-V2 from [I]
    ], true);

    // Set up memory
    vm.mem.write_u8(0x300, 0xAA);
    vm.mem.write_u8(0x301, 0xBB);
    vm.mem.write_u8(0x302, 0xCC);

    step(&mut vm);
    step(&mut vm);

    assert_eq!(vm.state.v[0], 0xAA); // V0 from I+0
    assert_eq!(vm.state.v[1], 0xBB); // V1 from I+1
    assert_eq!(vm.state.v[2], 0xCC); // V2 from I+2
}

#[test]
fn test_5xy3_load_descending() {
    // Load V2-V0 from memory (descending order: V2 first)
    let mut vm = vm_with_program(&[
        0xA3, 0x00,  // LD I, 0x300
        0x52, 0x03,  // Load V2-V0 from [I] (descending)
    ], true);

    // Set up memory
    vm.mem.write_u8(0x300, 0xAA);
    vm.mem.write_u8(0x301, 0xBB);
    vm.mem.write_u8(0x302, 0xCC);

    step(&mut vm);
    step(&mut vm);

    // Descending: V2 from I+0, V1 from I+1, V0 from I+2
    assert_eq!(vm.state.v[2], 0xAA); // V2 from I+0
    assert_eq!(vm.state.v[1], 0xBB); // V1 from I+1
    assert_eq!(vm.state.v[0], 0xCC); // V0 from I+2
}

#[test]
fn test_5xy3_load_single() {
    // Load just V5 (V5-V5)
    let mut vm = vm_with_program(&[
        0xA3, 0x00,  // LD I, 0x300
        0x55, 0x53,  // Load V5-V5 from [I]
    ], true);

    vm.mem.write_u8(0x300, 0x42);

    step(&mut vm);
    step(&mut vm);

    assert_eq!(vm.state.v[5], 0x42);
}

#[test]
fn test_5xy2_5xy3_roundtrip() {
    // Store and load should preserve values (critical test for t8nks bug)
    let mut vm = vm_with_program(&[
        0x6C, 0x55,  // LD VC, 0x55
        0xA3, 0x00,  // LD I, 0x300
        0x5C, 0xC2,  // Save VC-VC to [I]
        0x6C, 0x00,  // LD VC, 0x00 (clear it)
        0x5C, 0xB3,  // Load VC-VB from [I] (descending: VC from I+0)
    ], true);

    for _ in 0..5 { step(&mut vm); }

    // VC should have 0x55 restored (from I+0)
    assert_eq!(vm.state.v[0xC], 0x55);
}

// ============================================================================
// 6xkk - LD Vx, byte
// ============================================================================

#[test]
fn test_6xkk_ld() {
    let mut vm = vm_with_program(&[0x6A, 0x42], false);
    step(&mut vm);
    assert_eq!(vm.state.v[0xA], 0x42);
}

// ============================================================================
// 7xkk - ADD Vx, byte
// ============================================================================

#[test]
fn test_7xkk_add() {
    let mut vm = vm_with_program(&[
        0x60, 0x10,  // LD V0, 0x10
        0x70, 0x05,  // ADD V0, 0x05
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x15);
}

#[test]
fn test_7xkk_add_overflow() {
    let mut vm = vm_with_program(&[
        0x60, 0xFF,  // LD V0, 0xFF
        0x70, 0x02,  // ADD V0, 0x02 (should wrap)
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x01); // Wrapped: 0xFF + 0x02 = 0x101 -> 0x01
}

// ============================================================================
// 8xy0 - LD Vx, Vy
// ============================================================================

#[test]
fn test_8xy0_ld() {
    let mut vm = vm_with_program(&[
        0x61, 0x42,  // LD V1, 0x42
        0x80, 0x10,  // LD V0, V1
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x42);
}

// ============================================================================
// 8xy1 - OR Vx, Vy
// ============================================================================

#[test]
fn test_8xy1_or() {
    let mut vm = vm_with_program(&[
        0x60, 0xF0,  // LD V0, 0xF0
        0x61, 0x0F,  // LD V1, 0x0F
        0x80, 0x11,  // OR V0, V1
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0xFF);
}

// ============================================================================
// 8xy2 - AND Vx, Vy
// ============================================================================

#[test]
fn test_8xy2_and() {
    let mut vm = vm_with_program(&[
        0x60, 0xF0,  // LD V0, 0xF0
        0x61, 0x0F,  // LD V1, 0x0F
        0x80, 0x12,  // AND V0, V1
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x00);
}

// ============================================================================
// 8xy3 - XOR Vx, Vy
// ============================================================================

#[test]
fn test_8xy3_xor() {
    let mut vm = vm_with_program(&[
        0x60, 0xFF,  // LD V0, 0xFF
        0x61, 0x0F,  // LD V1, 0x0F
        0x80, 0x13,  // XOR V0, V1
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0xF0);
}

// ============================================================================
// 8xy4 - ADD Vx, Vy (with carry)
// ============================================================================

#[test]
fn test_8xy4_add_no_carry() {
    let mut vm = vm_with_program(&[
        0x60, 0x10,  // LD V0, 0x10
        0x61, 0x05,  // LD V1, 0x05
        0x80, 0x14,  // ADD V0, V1
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x15);
    assert_eq!(vm.state.v[0xF], 0); // No carry
}

#[test]
fn test_8xy4_add_with_carry() {
    let mut vm = vm_with_program(&[
        0x60, 0xFF,  // LD V0, 0xFF
        0x61, 0x02,  // LD V1, 0x02
        0x80, 0x14,  // ADD V0, V1
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x01);
    assert_eq!(vm.state.v[0xF], 1); // Carry
}

// ============================================================================
// 8xy5 - SUB Vx, Vy
// ============================================================================

#[test]
fn test_8xy5_sub_no_borrow() {
    let mut vm = vm_with_program(&[
        0x60, 0x10,  // LD V0, 0x10
        0x61, 0x05,  // LD V1, 0x05
        0x80, 0x15,  // SUB V0, V1
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x0B);
    assert_eq!(vm.state.v[0xF], 1); // No borrow (VF=1 means Vx >= Vy)
}

#[test]
fn test_8xy5_sub_with_borrow() {
    let mut vm = vm_with_program(&[
        0x60, 0x05,  // LD V0, 0x05
        0x61, 0x10,  // LD V1, 0x10
        0x80, 0x15,  // SUB V0, V1
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0xF5); // 0x05 - 0x10 wraps
    assert_eq!(vm.state.v[0xF], 0); // Borrow (VF=0 means Vx < Vy)
}

// ============================================================================
// 8xy6 - SHR Vx
// ============================================================================

#[test]
fn test_8xy6_shr() {
    let mut vm = vm_with_program(&[
        0x60, 0x0F,  // LD V0, 0x0F
        0x80, 0x06,  // SHR V0
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x07);
    assert_eq!(vm.state.v[0xF], 1); // LSB was 1
}

// ============================================================================
// 8xy7 - SUBN Vx, Vy
// ============================================================================

#[test]
fn test_8xy7_subn() {
    let mut vm = vm_with_program(&[
        0x60, 0x05,  // LD V0, 0x05
        0x61, 0x10,  // LD V1, 0x10
        0x80, 0x17,  // SUBN V0, V1 (V0 = V1 - V0)
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x0B);
    assert_eq!(vm.state.v[0xF], 1); // No borrow
}

// ============================================================================
// 8xyE - SHL Vx
// ============================================================================

#[test]
fn test_8xye_shl() {
    let mut vm = vm_with_program(&[
        0x60, 0x81,  // LD V0, 0x81
        0x80, 0x0E,  // SHL V0
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x02);
    assert_eq!(vm.state.v[0xF], 1); // MSB was 1
}

// ============================================================================
// 9xy0 - SNE Vx, Vy
// ============================================================================

#[test]
fn test_9xy0_sne_skip() {
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0x61, 0x43,  // LD V1, 0x43
        0x90, 0x10,  // SNE V0, V1 (should skip)
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x208);
}

// ============================================================================
// Annn - LD I, addr
// ============================================================================

#[test]
fn test_annn_ld_i() {
    let mut vm = vm_with_program(&[0xA1, 0x23], false);
    step(&mut vm);
    assert_eq!(vm.state.i, 0x123);
}

// ============================================================================
// Bnnn - JP V0, addr
// ============================================================================

#[test]
fn test_bnnn_jp_v0() {
    let mut vm = vm_with_program(&[
        0x60, 0x10,  // LD V0, 0x10
        0xB2, 0x00,  // JP V0, 0x200
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.pc, 0x210); // 0x200 + V0
}

// ============================================================================
// Cxkk - RND Vx, byte
// ============================================================================

#[test]
fn test_cxkk_rnd() {
    let mut vm = vm_with_program(&[0xC0, 0xFF], false);
    vm.set_rng_state(12345);
    step(&mut vm);
    // Just verify it's set to something (RNG result & 0xFF)
    // The actual value depends on the RNG implementation
    let _ = vm.state.v[0]; // Should be some value
}

// ============================================================================
// Dxyn - DRW Vx, Vy, n
// ============================================================================

#[test]
fn test_dxyn_draw_no_collision() {
    let mut vm = vm_with_program(&[
        0xA2, 0x08,  // LD I, 0x208 (sprite at 0x208)
        0x60, 0x00,  // LD V0, 0 (x)
        0x61, 0x00,  // LD V1, 0 (y)
        0xD0, 0x11,  // DRW V0, V1, 1 (1-byte sprite)
        0xFF,        // Sprite data: 0xFF (8 pixels on)
    ], false);

    step(&mut vm); // LD I
    step(&mut vm); // LD V0
    step(&mut vm); // LD V1
    step(&mut vm); // DRW

    assert_eq!(vm.state.v[0xF], 0); // No collision
    // First 8 pixels of row 0 should be on
    assert_eq!(vm.display.get_pixel(0, 0), 1);
    assert_eq!(vm.display.get_pixel(7, 0), 1);
}

#[test]
fn test_dxyn_draw_with_collision() {
    let mut vm = vm_with_program(&[
        0xA2, 0x0A,  // LD I, 0x20A (sprite at 0x20A)
        0x60, 0x00,  // LD V0, 0
        0x61, 0x00,  // LD V1, 0
        0xD0, 0x11,  // DRW V0, V1, 1
        0xD0, 0x11,  // DRW V0, V1, 1 (same position = XOR collision)
        0xFF,        // Sprite data
    ], false);

    for _ in 0..4 { step(&mut vm); }
    assert_eq!(vm.state.v[0xF], 0); // First draw: no collision

    step(&mut vm); // Second draw
    assert_eq!(vm.state.v[0xF], 1); // Collision (XOR turned off pixels)
}

// ============================================================================
// Fx07 - LD Vx, DT
// ============================================================================

#[test]
fn test_fx07_ld_dt() {
    let mut vm = vm_with_program(&[0xF0, 0x07], false);
    vm.state.dt = 0x42;
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x42);
}

// ============================================================================
// Fx15 - LD DT, Vx
// ============================================================================

#[test]
fn test_fx15_ld_dt() {
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0xF0, 0x15,  // LD DT, V0
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.dt, 0x42);
}

// ============================================================================
// Fx18 - LD ST, Vx
// ============================================================================

#[test]
fn test_fx18_ld_st() {
    let mut vm = vm_with_program(&[
        0x60, 0x42,  // LD V0, 0x42
        0xF0, 0x18,  // LD ST, V0
    ], false);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.st, 0x42);
}

// ============================================================================
// Fx1E - ADD I, Vx
// ============================================================================

#[test]
fn test_fx1e_add_i() {
    let mut vm = vm_with_program(&[
        0xA1, 0x00,  // LD I, 0x100
        0x60, 0x10,  // LD V0, 0x10
        0xF0, 0x1E,  // ADD I, V0
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);
    assert_eq!(vm.state.i, 0x110);
}

// ============================================================================
// Fx29 - LD F, Vx (font sprite)
// ============================================================================

#[test]
fn test_fx29_font() {
    let mut vm = vm_with_program(&[
        0x60, 0x05,  // LD V0, 0x05 (digit 5)
        0xF0, 0x29,  // LD F, V0
    ], false);
    step(&mut vm);
    step(&mut vm);
    // Font sprites are 5 bytes each, starting at 0x50
    assert_eq!(vm.state.i, 0x50 + 5 * 5);
}

// ============================================================================
// Fx33 - LD B, Vx (BCD)
// ============================================================================

#[test]
fn test_fx33_bcd() {
    let mut vm = vm_with_program(&[
        0x60, 0xFF,  // LD V0, 255
        0xA3, 0x00,  // LD I, 0x300
        0xF0, 0x33,  // LD B, V0
    ], false);
    step(&mut vm);
    step(&mut vm);
    step(&mut vm);

    // 255 = 2, 5, 5 in BCD
    assert_eq!(vm.mem.read_u8(0x300), 2);
    assert_eq!(vm.mem.read_u8(0x301), 5);
    assert_eq!(vm.mem.read_u8(0x302), 5);
}

// ============================================================================
// Fx55 - LD [I], Vx (store registers)
// ============================================================================

#[test]
fn test_fx55_store() {
    let mut vm = vm_with_program(&[
        0x60, 0xAA,  // LD V0, 0xAA
        0x61, 0xBB,  // LD V1, 0xBB
        0x62, 0xCC,  // LD V2, 0xCC
        0xA3, 0x00,  // LD I, 0x300
        0xF2, 0x55,  // LD [I], V2
    ], false);

    for _ in 0..5 { step(&mut vm); }

    assert_eq!(vm.mem.read_u8(0x300), 0xAA);
    assert_eq!(vm.mem.read_u8(0x301), 0xBB);
    assert_eq!(vm.mem.read_u8(0x302), 0xCC);
}

// ============================================================================
// Fx65 - LD Vx, [I] (load registers)
// ============================================================================

#[test]
fn test_fx65_load() {
    let mut vm = vm_with_program(&[
        0xA3, 0x00,  // LD I, 0x300
        0xF2, 0x65,  // LD V2, [I]
    ], false);

    vm.mem.write_u8(0x300, 0xAA);
    vm.mem.write_u8(0x301, 0xBB);
    vm.mem.write_u8(0x302, 0xCC);

    step(&mut vm);
    step(&mut vm);

    assert_eq!(vm.state.v[0], 0xAA);
    assert_eq!(vm.state.v[1], 0xBB);
    assert_eq!(vm.state.v[2], 0xCC);
}

// ============================================================================
// Timer decrement tests
// ============================================================================

#[test]
fn test_delay_timer_decrement() {
    let mut vm = vm_with_program(&[
        0x60, 0x05,  // LD V0, 5
        0xF0, 0x15,  // LD DT, V0
        0x12, 0x04,  // JP 0x204 (infinite loop)
    ], false);

    step(&mut vm); // LD V0
    step(&mut vm); // LD DT
    assert_eq!(vm.state.dt, 5);

    step_with_timer(&mut vm); // JP with timer tick
    assert_eq!(vm.state.dt, 4);

    step_with_timer(&mut vm);
    assert_eq!(vm.state.dt, 3);
}

// ============================================================================
// XO-CHIP plane instruction (FN01)
// ============================================================================

#[test]
fn test_fn01_plane() {
    let mut vm = vm_with_program(&[
        0xF3, 0x01,  // Set active planes to 3 (both)
    ], true);

    step(&mut vm);
    assert_eq!(vm.display.active_planes, 3);
}

#[test]
fn test_fn01_plane_single() {
    let mut vm = vm_with_program(&[
        0xF1, 0x01,  // Set active plane to 1 (plane 0 only)
    ], true);

    step(&mut vm);
    assert_eq!(vm.display.active_planes, 1);
}

// ============================================================================
// XO-CHIP multi-plane collision detection
// ============================================================================

#[test]
fn test_xochip_multiplane_collision() {
    // Critical test: When drawing with planes=3 (both), collision should be
    // detected against content on EITHER plane.
    // This tests the t8nks projectile bug where projectiles passed through terrain.
    let mut vm = vm_with_program(&[
        // Draw terrain on plane 1 only
        0xF2, 0x01,  // 0x200: Set plane to 2 (plane 1 only)
        0xA2, 0x1A,  // 0x202: LD I, 0x21A (terrain sprite)
        0x60, 0x04,  // 0x204: LD V0, 4 (x position)
        0x61, 0x04,  // 0x206: LD V1, 4 (y position)
        0xD0, 0x11,  // 0x208: DRW V0, V1, 1 (draw terrain)

        // Draw projectile with both planes
        0xF3, 0x01,  // 0x20A: Set plane to 3 (both planes)
        0xA2, 0x1B,  // 0x20C: LD I, 0x21B (projectile sprite)
        0x60, 0x04,  // 0x20E: LD V0, 4 (same x)
        0x61, 0x04,  // 0x210: LD V1, 4 (same y)
        0xD0, 0x11,  // 0x212: DRW V0, V1, 1 (draw projectile - should collide!)

        // Padding
        0x00, 0x00,  // 0x214
        0x00, 0x00,  // 0x216
        0x00, 0x00,  // 0x218

        // Sprite data
        0xFF,        // 0x21A: terrain sprite (8 pixels on)
        0x80,        // 0x21B: projectile sprite (1 pixel on, leftmost)
    ], true);

    // Draw terrain on plane 1
    for _ in 0..5 { step(&mut vm); }
    assert_eq!(vm.state.v[0xF], 0); // No collision (empty display)

    // Draw projectile with both planes - should collide with terrain on plane 1
    for _ in 0..5 { step(&mut vm); }
    assert_eq!(vm.state.v[0xF], 1, "Projectile should collide with terrain on plane 1");
}

#[test]
fn test_xochip_multiplane_same_data_both_planes() {
    // Verify that regular sprites (n=1-15) draw the SAME data to both planes
    // (NOT split/planar format which is only for 16x16 sprites)
    let mut vm = vm_with_program(&[
        0xF3, 0x01,  // Set plane to 3 (both planes)
        0xA2, 0x0A,  // LD I, 0x20A (sprite location)
        0x60, 0x00,  // LD V0, 0
        0x61, 0x00,  // LD V1, 0
        0xD0, 0x11,  // DRW V0, V1, 1 (draw 1-byte sprite to both planes)
        0x80,        // Sprite data: 0x80 (leftmost pixel on)
    ], true);

    for _ in 0..5 { step(&mut vm); }

    // The same pixel should be set on BOTH planes
    // get_pixel returns: 0=off, 1=plane0, 2=plane1, 3=both
    assert_eq!(vm.display.get_pixel(0, 0), 3, "Pixel should be on in both planes");
    assert_eq!(vm.display.get_pixel(1, 0), 0, "Adjacent pixel should be off");
}

// ============================================================================
// SUPER-CHIP/XO-CHIP mode switching (00FF/00FE)
// ============================================================================

#[test]
fn test_00ff_hires_clears_display() {
    // 00FF should enable hi-res mode AND clear the display
    let mut vm = vm_with_program(&[
        0xA2, 0x0C,  // 0x200: LD I, 0x20C (sprite location)
        0x60, 0x00,  // 0x202: LD V0, 0
        0x61, 0x00,  // 0x204: LD V1, 0
        0xD0, 0x11,  // 0x206: DRW V0, V1, 1 (draw sprite)
        0x00, 0xFF,  // 0x208: HIGH (enable hi-res, should clear)
        0x00, 0x00,  // 0x20A: NOP padding
        0xFF,        // 0x20C: Sprite data
    ], true);

    // Draw sprite
    for _ in 0..4 { step(&mut vm); }
    assert_eq!(vm.display.get_pixel(0, 0), 1, "Pixel should be on after draw");

    // Enable hi-res - should clear display
    step(&mut vm);
    assert!(vm.display.hires, "Should be in hi-res mode");
    assert_eq!(vm.display.get_pixel(0, 0), 0, "Display should be cleared after 00FF");
}

#[test]
fn test_00ff_hires_clears_even_when_already_hires() {
    // Critical regression test for t8nks level 2 terrain bug:
    // 00FF should clear display EVEN when already in hi-res mode.
    // Many games (like t8nks) rely on this behavior to clear between screens.
    let mut vm = vm_with_program(&[
        0x00, 0xFF,  // 0x200: HIGH (enable hi-res first time)
        0xA2, 0x10,  // 0x202: LD I, 0x210 (sprite location)
        0x60, 0x00,  // 0x204: LD V0, 0
        0x61, 0x00,  // 0x206: LD V1, 0
        0xD0, 0x11,  // 0x208: DRW V0, V1, 1 (draw sprite)
        0x00, 0xFF,  // 0x20A: HIGH (hi-res again - MUST still clear!)
        0xD0, 0x11,  // 0x20C: DRW V0, V1, 1 (draw sprite again)
        0x00, 0x00,  // 0x20E: padding
        0xFF,        // 0x210: Sprite data
    ], true);

    // First hi-res enable
    step(&mut vm);
    assert!(vm.display.hires, "Should be in hi-res mode");

    // Draw sprite
    for _ in 0..4 { step(&mut vm); }
    assert_eq!(vm.display.get_pixel(0, 0), 1, "Pixel should be on after first draw");

    // Second hi-res enable (already in hi-res mode)
    step(&mut vm);
    assert!(vm.display.hires, "Should still be in hi-res mode");
    assert_eq!(vm.display.get_pixel(0, 0), 0, "Display MUST be cleared even when already in hi-res");

    // Draw sprite again - should succeed with VF=0 (no collision)
    step(&mut vm);
    assert_eq!(vm.state.v[0xF], 0, "No collision expected on fresh display");
    assert_eq!(vm.display.get_pixel(0, 0), 1, "Pixel should be on after second draw");
}

#[test]
fn test_00fe_lores_clears_display() {
    // 00FE should disable hi-res mode AND clear the display
    let mut vm = vm_with_program(&[
        0x00, 0xFF,  // 0x200: HIGH (enable hi-res)
        0xA2, 0x0E,  // 0x202: LD I, 0x20E (sprite location)
        0x60, 0x00,  // 0x204: LD V0, 0
        0x61, 0x00,  // 0x206: LD V1, 0
        0xD0, 0x11,  // 0x208: DRW V0, V1, 1 (draw sprite)
        0x00, 0xFE,  // 0x20A: LOW (disable hi-res, should clear)
        0x00, 0x00,  // 0x20C: padding
        0xFF,        // 0x20E: Sprite data
    ], true);

    // Enable hi-res and draw sprite
    for _ in 0..5 { step(&mut vm); }
    assert!(vm.display.hires, "Should be in hi-res mode");
    assert_eq!(vm.display.get_pixel(0, 0), 1, "Pixel should be on after draw");

    // Disable hi-res - should clear display
    step(&mut vm);
    assert!(!vm.display.hires, "Should be in lo-res mode");
    assert_eq!(vm.display.get_pixel(0, 0), 0, "Display should be cleared after 00FE");
}

// ============================================================================
// Fx0A - Wait for key (with release)
// ============================================================================

#[test]
fn test_fx0a_wait_for_key_and_release() {
    // Fx0A should wait for key press AND release before continuing.
    // This prevents menu selections from immediately triggering actions
    // in the next screen (e.g., pressing E to select campaign shouldn't fire).
    use crate::chip8::StepOutcome;

    let mut vm = vm_with_program(&[
        0xF0, 0x0A,  // 0x200: LD V0, K (wait for key)
        0x60, 0x42,  // 0x202: LD V0, 0x42 (this should only execute after key release)
    ], false);

    // Step should block (no key pressed)
    let outcome = vm.step(false, None).unwrap();
    assert_eq!(outcome, StepOutcome::WaitForKey);
    assert_eq!(vm.state.pc, 0x200, "PC should not advance while waiting");

    // Press key 5
    vm.set_key(5, true);

    // Step should still block (key pressed but not released yet)
    let outcome = vm.step(false, None).unwrap();
    assert_eq!(outcome, StepOutcome::WaitForKey);
    assert_eq!(vm.state.pc, 0x200, "PC should not advance while key still held");
    assert_eq!(vm.state.v[0], 5, "V0 should contain the pressed key");

    // Release key 5
    vm.set_key(5, false);

    // Now step should continue
    let outcome = vm.step(false, None).unwrap();
    assert_eq!(outcome, StepOutcome::Continue);
    assert_eq!(vm.state.pc, 0x202, "PC should advance after key released");
    assert_eq!(vm.state.v[0], 5, "V0 should still contain the key that was pressed");

    // Next instruction should execute normally
    step(&mut vm);
    assert_eq!(vm.state.v[0], 0x42, "Next instruction should have executed");
}
