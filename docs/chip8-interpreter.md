# CHIP-8 Interpreter

This document describes the CHIP-8 interpreter implementation and instruction set.

## Instruction Set

CHIP-8 has 35 opcodes, all 2 bytes long and stored big-endian. The following notation is used:

- `nnn` - 12-bit address (lowest 12 bits)
- `kk` - 8-bit constant (lowest 8 bits)
- `x` - 4-bit register index (bits 8-11)
- `y` - 4-bit register index (bits 4-7)
- `n` - 4-bit constant (lowest 4 bits)

### System Instructions

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0x0000` | HALT | Non-standard halt (execution stops) |
| `0x00E0` | CLS | Clear display |
| `0x00EE` | RET | Return from subroutine |
| `0x0nnn` | SYS | Machine code call (ignored) |

### Jump and Call

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0x1nnn` | JP addr | Jump to address nnn |
| `0x2nnn` | CALL addr | Call subroutine at nnn |
| `0xBnnn` | JP V0, addr | Jump to nnn + V0 |

### Skip Instructions

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0x3xkk` | SE Vx, byte | Skip if Vx == kk |
| `0x4xkk` | SNE Vx, byte | Skip if Vx != kk |
| `0x5xy0` | SE Vx, Vy | Skip if Vx == Vy |
| `0x9xy0` | SNE Vx, Vy | Skip if Vx != Vy |

### Load Instructions

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0x6xkk` | LD Vx, byte | Set Vx = kk |
| `0x8xy0` | LD Vx, Vy | Set Vx = Vy |
| `0xAnnn` | LD I, addr | Set I = nnn |
| `0xFx07` | LD Vx, DT | Set Vx = delay timer |
| `0xFx0A` | LD Vx, K | Wait for key press, store in Vx |
| `0xFx15` | LD DT, Vx | Set delay timer = Vx |
| `0xFx18` | LD ST, Vx | Set sound timer = Vx |
| `0xFx29` | LD F, Vx | Set I = sprite address for digit Vx |
| `0xFx33` | LD B, Vx | Store BCD of Vx at I, I+1, I+2 |
| `0xFx55` | LD [I], Vx | Store V0..Vx at I..I+x |
| `0xFx65` | LD Vx, [I] | Load V0..Vx from I..I+x |

### Arithmetic Instructions

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0x7xkk` | ADD Vx, byte | Vx = Vx + kk (no carry flag) |
| `0x8xy4` | ADD Vx, Vy | Vx = Vx + Vy, VF = carry |
| `0x8xy5` | SUB Vx, Vy | Vx = Vx - Vy, VF = NOT borrow |
| `0x8xy7` | SUBN Vx, Vy | Vx = Vy - Vx, VF = NOT borrow |
| `0xFx1E` | ADD I, Vx | I = I + Vx |

### Bitwise Instructions

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0x8xy1` | OR Vx, Vy | Vx = Vx OR Vy |
| `0x8xy2` | AND Vx, Vy | Vx = Vx AND Vy |
| `0x8xy3` | XOR Vx, Vy | Vx = Vx XOR Vy |
| `0x8xy6` | SHR Vx {, Vy} | Shift right, VF = LSB |
| `0x8xyE` | SHL Vx {, Vy} | Shift left, VF = MSB |

### Random

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0xCxkk` | RND Vx, byte | Vx = random byte AND kk |

### Display

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0xDxyn` | DRW Vx, Vy, n | Draw n-byte sprite at (Vx, Vy), VF = collision |

### Input

| Opcode | Mnemonic | Description |
|--------|----------|-------------|
| `0xEx9E` | SKP Vx | Skip if key Vx is pressed |
| `0xExA1` | SKNP Vx | Skip if key Vx is not pressed |

## Instruction Decoding

Instructions are decoded into a `DecodedInstr` struct:

```rust
pub struct DecodedInstr {
    pub opcode: u16,  // Full 16-bit opcode
    pub n1: u8,       // First nibble (bits 12-15)
    pub x: u8,        // Second nibble (bits 8-11)
    pub y: u8,        // Third nibble (bits 4-7)
    pub n: u8,        // Fourth nibble (bits 0-3)
    pub kk: u8,       // Lower byte (bits 0-7)
    pub nnn: u16,     // Lower 12 bits (bits 0-11)
}
```

## Execution Outcomes

Each step returns one of three outcomes:

| Outcome | Description |
|---------|-------------|
| `Continue` | Normal execution, proceed to next instruction |
| `WaitForKey` | Blocked on `Fx0A`, PC unchanged until key pressed |
| `Halt` | Encountered `0x0000`, execution complete |

## Display Implementation

The display is 64x32 monochrome pixels:

- Packed as 32 rows of 64-bit integers (bit 0 = x=0)
- Sprites are XORed onto the display
- Collision (VF=1) occurs when any pixel is turned off
- Coordinates wrap around screen edges

### Sprite Drawing Algorithm

For `DRW Vx, Vy, n`:

1. Read n bytes from memory starting at I
2. For each byte (row):
   - For each bit (column) that is set:
     - XOR the pixel at (Vx + col, Vy + row)
     - If pixel was turned off, set collision flag
3. Set VF = collision flag

## Timers

CHIP-8 has two 8-bit timers that decrement at 60Hz:

- **Delay Timer (DT)** - General-purpose countdown
- **Sound Timer (ST)** - Beeps while non-zero

Timer handling is configurable via `TimerTickPolicy`:

| Policy | Behavior |
|--------|----------|
| `Explicit` | Caller specifies when 60Hz tick occurs (for zkVM traces) |
| `EveryInstruction` | Timers decrement on every step (simplified mode) |

## Memory Operations

All memory operations are recorded in the witness:

- **Opcode fetch**: Two reads at PC and PC+1
- **Sprite load**: Reads from I through I+n-1
- **BCD store**: Three writes at I, I+1, I+2
- **Register store/load**: Reads or writes from I through I+x

## RNG Implementation

The RNG uses XorShift32:

```rust
fn next_u32(&mut self) -> u32 {
    let mut x = self.state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    self.state = x;
    x
}
```

Properties:
- Period: 2^32 - 1
- Deterministic given seed
- No zero state (0 maps to 0xDEADBEEF)
