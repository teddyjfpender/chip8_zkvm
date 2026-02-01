//! Phase 2: VM Integration Tests (TDD)
//!
//! These tests verify that the WORMS-8 VM can execute assembled game bytecode
//! and that the extended opcodes work correctly.

#[cfg(test)]
mod tests {
    use crate::worms8::asm::{assemble, game_rom, EpochManager, EpochConfig};
    use crate::worms8::vm::{Worms8, StepOutcome};

    /// Helper to run VM until halt or max steps
    fn run_until_halt(vm: &mut Worms8, max_steps: usize) -> usize {
        let mut steps = 0;
        for _ in 0..max_steps {
            match vm.step(false) {
                Ok(StepOutcome::Halt) => break,
                Ok(_) => steps += 1,
                Err(_) => break,
            }
        }
        steps
    }

    /// Test that the game ROM can be loaded into the VM
    #[test]
    fn test_game_rom_loads() {
        let rom = game_rom();
        assert!(!rom.is_empty(), "Game ROM should not be empty");

        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        // PC should be at 0x200 (entry point)
        assert_eq!(vm.state.pc, 0x200);

        // ROM should be in memory
        assert_eq!(vm.mem.read_u8(0x200), rom[0]);
        assert_eq!(vm.mem.read_u8(0x201), rom[1]);
    }

    /// Test that basic execution works (a few steps)
    #[test]
    fn test_basic_execution() {
        let source = r#"
            .org 0x200
            LD V0, 42
            LD V1, 10
            ADD V0, V1
            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        // Execute 3 instructions
        for _ in 0..3 {
            let _ = vm.step(false);
        }

        // V0 should be 42 + 10 = 52
        assert_eq!(vm.state.v[0], 52);
        assert_eq!(vm.state.v[1], 10);
    }

    /// Test LDIO instruction (load from I+offset without modifying I)
    #[test]
    fn test_ldio_instruction() {
        let source = r#"
            .org 0x200
            LD I, 0x300           ; I = 0x300
            LD V0, 0xAB
            LD [I], V0            ; Store 0xAB at 0x300
            LDIO V1, 0            ; V1 = [I + 0] = 0xAB
            LD V0, 0xCD
            LD I, 0x304           ; I = 0x304
            LD [I], V0            ; Store 0xCD at 0x304
            LD I, 0x300           ; I = 0x300 again
            LDIO V2, 4            ; V2 = [I + 4] = 0xCD (I still 0x300)
            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        run_until_halt(&mut vm, 20);

        assert_eq!(vm.state.v[1], 0xAB, "LDIO V1, 0 should load 0xAB");
        assert_eq!(vm.state.v[2], 0xCD, "LDIO V2, 4 should load 0xCD");
        assert_eq!(vm.state.i, 0x300, "I should remain at 0x300");
    }

    /// Test STIO instruction (store to I+offset without modifying I)
    #[test]
    fn test_stio_instruction() {
        let source = r#"
            .org 0x200
            LD I, 0x400           ; I = 0x400
            LD V0, 0x11
            STIO V0, 0            ; [I + 0] = 0x11
            LD V0, 0x22
            STIO V0, 5            ; [I + 5] = 0x22
            LD V0, 0x33
            STIO V0, 10           ; [I + 10] = 0x33
            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        run_until_halt(&mut vm, 20);

        assert_eq!(vm.mem.read_u8(0x400), 0x11);
        assert_eq!(vm.mem.read_u8(0x405), 0x22);
        assert_eq!(vm.mem.read_u8(0x40A), 0x33);
        assert_eq!(vm.state.i, 0x400, "I should remain at 0x400");
    }

    /// Test SUBI instruction (I = I - Vx)
    #[test]
    fn test_subi_instruction() {
        let source = r#"
            .org 0x200
            LD I, 0x500           ; I = 0x500
            LD V0, 0x10
            SUBI V0               ; I = I - V0 = 0x4F0
            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        run_until_halt(&mut vm, 10);

        assert_eq!(vm.state.i, 0x4F0, "I should be 0x500 - 0x10 = 0x4F0");
    }

    /// Test LDAI instruction (array indexing: I = base + (Vx << shift))
    #[test]
    fn test_ldai_instruction() {
        let source = r#"
            .org 0x200
            .equ BASE, 0x1100
            .equ SHIFT, 5         ; Element size = 32 = 2^5
            LD V2, 3              ; Index = 3
            LDAI BASE, V2, SHIFT  ; I = 0x1100 + (3 << 5) = 0x1100 + 96 = 0x1160
            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        run_until_halt(&mut vm, 10);

        assert_eq!(vm.state.i, 0x1160, "I should be 0x1100 + (3 << 5) = 0x1160");
    }

    /// Test JPGT instruction (jump if greater than)
    #[test]
    fn test_jpgt_instruction() {
        let source = r#"
            .org 0x200
            LD V0, 10
            LD V1, 5
            JPGT V0, V1, is_greater ; V0 > V1, should jump
            LD V2, 0xFF             ; Should NOT execute
            HALT
        is_greater:
            LD V2, 0x42             ; Should execute
            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        run_until_halt(&mut vm, 20);

        assert_eq!(vm.state.v[2], 0x42, "Should have jumped to is_greater");
    }

    /// Test JPGT instruction (no jump case)
    #[test]
    fn test_jpgt_no_jump() {
        let source = r#"
            .org 0x200
            LD V0, 5
            LD V1, 10
            JPGT V0, V1, is_greater ; V0 < V1, should NOT jump
            LD V2, 0x42             ; Should execute
            HALT
        is_greater:
            LD V2, 0xFF             ; Should NOT execute
            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        run_until_halt(&mut vm, 20);

        assert_eq!(vm.state.v[2], 0x42, "Should NOT have jumped");
    }

    /// Test math extensions (MOD, MIN, MAX)
    #[test]
    fn test_math_extensions() {
        let source = r#"
            .org 0x200
            ; Test MOD
            LD V0, 17
            LD V1, 5
            MOD V0, V1            ; V0 = 17 mod 5 = 2

            ; Test MIN
            LD V2, 30
            LD V3, 20
            MIN V2, V3            ; V2 = min(30, 20) = 20

            ; Test MAX
            LD V4, 10
            LD V5, 25
            MAX V4, V5            ; V4 = max(10, 25) = 25

            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        run_until_halt(&mut vm, 20);

        assert_eq!(vm.state.v[0], 2, "17 mod 5 should be 2");
        assert_eq!(vm.state.v[2], 20, "min(30, 20) should be 20");
        assert_eq!(vm.state.v[4], 25, "max(10, 25) should be 25");
    }

    /// Test DJNZ instruction (decrement and jump if not zero)
    #[test]
    fn test_djnz_loop() {
        let source = r#"
            .org 0x200
            LD V0, 5              ; Counter = 5
            LD V1, 0              ; Accumulator = 0
        loop:
            ADD V1, 10            ; Accumulator += 10
            DJNZ V0, loop         ; Counter--, jump if != 0
            HALT                  ; V1 should be 50 (5 * 10)
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        run_until_halt(&mut vm, 50);

        assert_eq!(vm.state.v[0], 0, "Counter should be 0");
        assert_eq!(vm.state.v[1], 50, "5 iterations * 10 = 50");
    }

    /// Test that the game initializes correctly
    #[test]
    fn test_game_initialization() {
        let rom = game_rom();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        // Run enough steps to complete init_game and init_worms
        // The game starts with CALL init_game, which does setup
        run_until_halt(&mut vm, 500);

        // Check that game state was initialized
        // Phase should be PHASE_AIMING (1)
        let phase = vm.mem.read_u8(0x1000);
        assert_eq!(phase, 1, "Game phase should be AIMING (1)");

        // First worm should have health = 100 (at offset 9)
        let worm0_health = vm.mem.read_u8(0x1100 + 9);
        assert_eq!(worm0_health, 100, "Worm 0 should have 100 health");

        // Second worm at offset 32
        let worm1_health = vm.mem.read_u8(0x1100 + 32 + 9);
        assert_eq!(worm1_health, 100, "Worm 1 should have 100 health");
    }

    /// Test epoch tracking during execution
    #[test]
    fn test_epoch_instruction_counting() {
        let source = r#"
            .org 0x200
            LD V0, 0
            LD V0, 1
            LD V0, 2
            LD V0, 3
            LD V0, 4
            HALT
        "#;

        let rom = assemble(source).unwrap();
        let mut vm = Worms8::new();
        vm.load_rom(&rom);

        let config = EpochConfig {
            turns_per_epoch: 0,
            max_instructions_per_epoch: 100,
            ..Default::default()
        };
        let mut epoch_mgr = EpochManager::new(config);

        // Start epoch
        epoch_mgr.begin_epoch([0u8; 32]);

        // Execute and count
        let mut instruction_count = 0;
        for _ in 0..10 {
            match vm.step(false) {
                Ok(StepOutcome::Halt) => break,
                Ok(_) => {
                    epoch_mgr.record_instruction();
                    instruction_count += 1;
                }
                Err(_) => break,
            }
        }

        // Should have executed 5 LD + HALT attempt = 5-6 instructions
        assert!(instruction_count >= 5, "Should have executed at least 5 instructions");

        // End epoch
        let epoch = epoch_mgr.end_epoch([0u8; 32]).unwrap();
        assert_eq!(epoch.instruction_count, instruction_count as u64);
    }
}
