# CHIP-8 ROMs

This directory contains CHIP-8 ROMs for testing and playing.

## Games

### Pong (`pong.ch8`)

Classic 2-player Pong game.

| Player | Action | CHIP-8 Key | Keyboard |
|--------|--------|------------|----------|
| Left | Move Up | 1 | **1** |
| Left | Move Down | 4 | **Q** |
| Right | Move Up | C | **4** |
| Right | Move Down | D | **R** |

```bash
cargo run --features ui --release -- play roms/pong.ch8 --speed 500
```

---

### Space Invaders (`space_invaders.ch8`)

Classic arcade shooter.

| Action | CHIP-8 Key | Keyboard |
|--------|------------|----------|
| Move Left | 4 | **Q** |
| Move Right | 6 | **E** |
| Fire | 5 | **W** |

```bash
cargo run --features ui --release -- play roms/space_invaders.ch8
```

---

### Snake (`snake/snake.ch8`)

See [snake/README.md](snake/README.md) for details.

| Action | Keyboard |
|--------|----------|
| Move | **W/A/S/D** |

```bash
cargo run --features ui --release -- play roms/snake/snake.ch8
```

---

### T8NKS (`t8nks/t8nks.ch8`)

Tank battle game. **Requires XO-CHIP mode.**

See [t8nks/README.md](t8nks/README.md) for details.

| Action | Keyboard |
|--------|----------|
| Aim | **W/A/S/D** |
| Fire | **E** |
| Weapons | **1/2/3** |

```bash
cargo run --features ui --release -- play roms/t8nks/t8nks.ch8 --xochip
```

---

## Test ROMs

These are simple test programs, not interactive games:

| ROM | Purpose |
|-----|---------|
| `demo.ch8` | Basic display test |
| `test_loop.ch8` | Simple loop for benchmarking |
| `complex_test.ch8` | Multiple instruction test |
| `big_test.ch8` | Larger instruction sequence |

```bash
# Run test ROMs (non-interactive)
cargo run --release -- run roms/demo.ch8 --steps 100 --verify
```

---

## Keyboard Reference

Standard CHIP-8 to keyboard mapping used by all games:

```
CHIP-8 Keypad:    Your Keyboard:
+---+---+---+---+  +---+---+---+---+
| 1 | 2 | 3 | C |  | 1 | 2 | 3 | 4 |
+---+---+---+---+  +---+---+---+---+
| 4 | 5 | 6 | D |  | Q | W | E | R |
+---+---+---+---+  +---+---+---+---+
| 7 | 8 | 9 | E |  | A | S | D | F |
+---+---+---+---+  +---+---+---+---+
| A | 0 | B | F |  | Z | X | C | V |
+---+---+---+---+  +---+---+---+---+
```

Press **ESC** to end the game and generate proof (if `--prove` flag is used).
