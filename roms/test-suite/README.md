# CHIP-8 Test Suite

Test ROMs from the [Timendus CHIP-8 Test Suite](https://github.com/Timendus/chip8-test-suite).

## Running Tests

```bash
# Run all automated tests
cargo test --lib

# Run visual tests (displays ASCII output for manual inspection)
cargo test --lib visual_tests -- --nocapture --ignored

# Run a specific visual test
cargo test --lib visual_corax -- --nocapture --ignored
```

## Test ROMs

| ROM | Description | Mode |
|-----|-------------|------|
| `1-chip8-logo.ch8` | Basic drawing test | CHIP-8 |
| `2-ibm-logo.ch8` | Unaligned sprite test | CHIP-8 |
| `3-corax+.ch8` | Comprehensive opcode validation | CHIP-8 |
| `4-flags.ch8` | Arithmetic flag behavior | CHIP-8 |
| `5-quirks.ch8` | Platform-specific behavior | All |
| `6-keypad.ch8` | Key input validation | All |
| `8-scrolling.ch8` | Scroll instruction test | SUPER-CHIP/XO-CHIP |

## Visual Test Results

Visual tests print the display as ASCII art:
- ` ` (space) = pixel off
- `█` = plane 0 on
- `▒` = plane 1 on
- `▓` = both planes on

## Memory Overrides

Some tests require a memory override at address `0x1FF` to select the test mode:

**Quirks Test (5-quirks.ch8):**
- `1` = CHIP-8
- `2` = SUPER-CHIP modern
- `3` = XO-CHIP
- `4` = SUPER-CHIP legacy

**Scrolling Test (8-scrolling.ch8):**
- `1` = SUPER-CHIP lores modern
- `2` = SUPER-CHIP lores legacy
- `3` = SUPER-CHIP hires
- `4` = XO-CHIP lores
- `5` = XO-CHIP hires

## Expected Results

- **Corax+**: All opcodes should show checkmarks (✓)
- **Flags**: All tests should show checkmarks
- **Quirks**: Behavior should match selected platform
- **Scrolling**: All arrows should be aligned within their boxes
