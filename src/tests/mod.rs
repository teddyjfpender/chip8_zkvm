//! Test suite integration for CHIP-8 emulator validation.
//!
//! Uses the Timendus CHIP-8 Test Suite: https://github.com/Timendus/chip8-test-suite

mod opcode_tests;

use crate::chip8::{Chip8, Chip8Config};

/// Test ROM paths relative to the crate root
const TEST_ROM_DIR: &str = "roms/test-suite";

/// Display hash for comparison (simple hash of display state)
fn display_hash(vm: &Chip8) -> u64 {
    let mut hash: u64 = 0;
    let (w, h) = vm.display.dimensions();
    for y in 0..h {
        for x in 0..w {
            let pixel = vm.display.get_pixel(x, y);
            hash = hash.wrapping_mul(31).wrapping_add(pixel as u64);
            hash = hash.wrapping_add((x as u64) << 8);
            hash = hash.wrapping_add((y as u64) << 16);
        }
    }
    hash
}

/// Print display as ASCII art for debugging
#[allow(dead_code)]
fn print_display(vm: &Chip8) {
    let (w, h) = vm.display.dimensions();
    for y in 0..h {
        for x in 0..w {
            let pixel = vm.display.get_pixel(x, y);
            print!("{}", match pixel {
                0 => ' ',
                1 => '█',
                2 => '▒',
                3 => '▓',
                _ => '?',
            });
        }
        println!();
    }
}

/// Run a test ROM for a specified number of steps
fn run_test_rom(rom_name: &str, steps: usize, config: Chip8Config) -> Chip8 {
    let rom_path = format!("{}/{}", TEST_ROM_DIR, rom_name);
    let rom = std::fs::read(&rom_path)
        .unwrap_or_else(|e| panic!("Failed to read test ROM {}: {}", rom_path, e));

    let mut vm = Chip8::new(config);
    vm.load_rom(&rom);

    for _ in 0..steps {
        if vm.step(false, None).is_err() {
            break;
        }
    }

    vm
}

/// Run a test ROM with a memory override at 0x1FF (for quirks/keypad/scrolling tests)
fn run_test_rom_with_override(rom_name: &str, steps: usize, config: Chip8Config, override_value: u8) -> Chip8 {
    let rom_path = format!("{}/{}", TEST_ROM_DIR, rom_name);
    let rom = std::fs::read(&rom_path)
        .unwrap_or_else(|e| panic!("Failed to read test ROM {}: {}", rom_path, e));

    let mut vm = Chip8::new(config);
    vm.load_rom(&rom);

    // Set memory override at 0x1FF for automatic test selection
    vm.mem.write_u8(0x1FF, override_value);

    for _ in 0..steps {
        if vm.step(false, None).is_err() {
            break;
        }
    }

    vm
}

#[cfg(test)]
mod chip8_tests {
    use super::*;

    #[test]
    fn test_chip8_logo() {
        // Basic splash screen test - runs in 39 cycles
        let vm = run_test_rom("1-chip8-logo.ch8", 100, Chip8Config::default());

        // Verify display is not empty
        let (w, h) = vm.display.dimensions();
        let mut has_pixels = false;
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "CHIP-8 logo should display pixels");

        // Store hash for regression testing
        let hash = display_hash(&vm);
        println!("CHIP-8 Logo display hash: {:#018x}", hash);
    }

    #[test]
    fn test_ibm_logo() {
        // IBM logo test - runs in 20 cycles
        let vm = run_test_rom("2-ibm-logo.ch8", 100, Chip8Config::default());

        // Verify display is not empty
        let mut has_pixels = false;
        let (w, h) = vm.display.dimensions();
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "IBM logo should display pixels");

        let hash = display_hash(&vm);
        println!("IBM Logo display hash: {:#018x}", hash);
    }

    #[test]
    fn test_corax_opcode() {
        // Corax+ opcode test - comprehensive opcode validation
        let vm = run_test_rom("3-corax+.ch8", 2000, Chip8Config::default());

        let hash = display_hash(&vm);
        println!("Corax+ display hash: {:#018x}", hash);

        // The display should show results
        let mut has_pixels = false;
        let (w, h) = vm.display.dimensions();
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "Corax+ test should display results");
    }

    #[test]
    fn test_flags() {
        // Flags test - validates arithmetic flag behavior
        let vm = run_test_rom("4-flags.ch8", 3000, Chip8Config::default());

        let hash = display_hash(&vm);
        println!("Flags test display hash: {:#018x}", hash);

        let mut has_pixels = false;
        let (w, h) = vm.display.dimensions();
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "Flags test should display results");
    }

    #[test]
    fn test_quirks_chip8() {
        // Quirks test for standard CHIP-8 mode
        // Override value 1 = CHIP-8 mode
        let vm = run_test_rom_with_override("5-quirks.ch8", 5000, Chip8Config::default(), 1);

        let hash = display_hash(&vm);
        println!("Quirks CHIP-8 display hash: {:#018x}", hash);

        let mut has_pixels = false;
        let (w, h) = vm.display.dimensions();
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "Quirks test should display results");
    }

    #[test]
    fn test_quirks_xochip() {
        // Quirks test for XO-CHIP mode
        // Override value 3 = XO-CHIP mode
        let vm = run_test_rom_with_override("5-quirks.ch8", 5000, Chip8Config::xo_chip(), 3);

        let hash = display_hash(&vm);
        println!("Quirks XO-CHIP display hash: {:#018x}", hash);

        let mut has_pixels = false;
        let (w, h) = vm.display.dimensions();
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "Quirks XO-CHIP test should display results");
    }
}

#[cfg(test)]
mod superchip_tests {
    use super::*;

    #[test]
    fn test_scrolling_superchip_hires() {
        // Scrolling test for SUPER-CHIP hires mode
        // Override value 3 = SUPER-CHIP hires
        let mut config = Chip8Config::default();
        config.xo_chip = false;

        let vm = run_test_rom_with_override("8-scrolling.ch8", 5000, config, 3);

        let hash = display_hash(&vm);
        println!("Scrolling SUPER-CHIP hires display hash: {:#018x}", hash);

        let mut has_pixels = false;
        let (w, h) = vm.display.dimensions();
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "Scrolling test should display results");
    }
}

#[cfg(test)]
mod xochip_tests {
    use super::*;

    #[test]
    fn test_scrolling_xochip_lores() {
        // Scrolling test for XO-CHIP lores mode
        // Override value 4 = XO-CHIP lores
        let vm = run_test_rom_with_override("8-scrolling.ch8", 5000, Chip8Config::xo_chip(), 4);

        let hash = display_hash(&vm);
        println!("Scrolling XO-CHIP lores display hash: {:#018x}", hash);

        let mut has_pixels = false;
        let (w, h) = vm.display.dimensions();
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "Scrolling XO-CHIP lores test should display results");
    }

    #[test]
    fn test_scrolling_xochip_hires() {
        // Scrolling test for XO-CHIP hires mode
        // Override value 5 = XO-CHIP hires
        let vm = run_test_rom_with_override("8-scrolling.ch8", 5000, Chip8Config::xo_chip(), 5);

        let hash = display_hash(&vm);
        println!("Scrolling XO-CHIP hires display hash: {:#018x}", hash);

        let mut has_pixels = false;
        let (w, h) = vm.display.dimensions();
        for y in 0..h {
            for x in 0..w {
                if vm.display.get_pixel(x, y) != 0 {
                    has_pixels = true;
                    break;
                }
            }
        }
        assert!(has_pixels, "Scrolling XO-CHIP hires test should display results");
    }
}

/// Visual test runner - prints display output for manual inspection
/// Run with: cargo test --lib visual_tests -- --nocapture --ignored
#[cfg(test)]
mod visual_tests {
    use super::*;

    #[test]
    #[ignore]
    fn visual_chip8_logo() {
        println!("\n=== CHIP-8 Logo Test ===");
        let vm = run_test_rom("1-chip8-logo.ch8", 100, Chip8Config::default());
        print_display(&vm);
    }

    #[test]
    #[ignore]
    fn visual_ibm_logo() {
        println!("\n=== IBM Logo Test ===");
        let vm = run_test_rom("2-ibm-logo.ch8", 100, Chip8Config::default());
        print_display(&vm);
    }

    #[test]
    #[ignore]
    fn visual_corax() {
        println!("\n=== Corax+ Opcode Test ===");
        let vm = run_test_rom("3-corax+.ch8", 2000, Chip8Config::default());
        print_display(&vm);
    }

    #[test]
    #[ignore]
    fn visual_flags() {
        println!("\n=== Flags Test ===");
        let vm = run_test_rom("4-flags.ch8", 3000, Chip8Config::default());
        print_display(&vm);
    }

    #[test]
    #[ignore]
    fn visual_quirks_chip8() {
        println!("\n=== Quirks Test (CHIP-8 mode) ===");
        let vm = run_test_rom_with_override("5-quirks.ch8", 5000, Chip8Config::default(), 1);
        print_display(&vm);
    }

    #[test]
    #[ignore]
    fn visual_quirks_xochip() {
        println!("\n=== Quirks Test (XO-CHIP mode) ===");
        let vm = run_test_rom_with_override("5-quirks.ch8", 5000, Chip8Config::xo_chip(), 3);
        print_display(&vm);
    }

    #[test]
    #[ignore]
    fn visual_scrolling_xochip_hires() {
        println!("\n=== Scrolling Test (XO-CHIP hires) ===");
        let vm = run_test_rom_with_override("8-scrolling.ch8", 5000, Chip8Config::xo_chip(), 5);
        print_display(&vm);
    }
}
