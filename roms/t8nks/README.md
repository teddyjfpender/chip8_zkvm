# T8NKS

A tank battle game for XO-CHIP. Features multiple levels and weapons.

**Requires XO-CHIP mode** (`--xochip` flag)

## Controls

| Action | CHIP-8 Key | Keyboard |
|--------|------------|----------|
| Aim Up | 5 | **W** |
| Aim Left | 7 | **A** |
| Aim Down | 8 | **S** |
| Aim Right | 9 | **D** |
| Fire | 6 | **E** |
| Weapon 1 | 1 | **1** |
| Weapon 2 | 2 | **2** |
| Weapon 3 | 3 | **3** |

## How to Play

```bash
# Play interactively (XO-CHIP mode required)
cargo run --features ui --release -- play roms/t8nks/t8nks.ch8 --xochip

# Play and generate ZK proof
cargo run --features "ui,stwo" --release -- play roms/t8nks/t8nks.ch8 --xochip --prove

# Adjust speed if needed (default 700 Hz)
cargo run --features "ui,stwo" --release -- play roms/t8nks/t8nks.ch8 --xochip --speed 1000 --prove
```

## Gameplay

- Use WASD to aim your tank's turret
- Press E to fire
- Switch weapons with 1, 2, or 3
- Destroy enemy tanks to advance through levels

## Credits

- Game by various contributors
- Levels by Mastigophoran, InternetJanitor, Everdraed, Tann, and JamesRossi

## Source

- `t8nks.8o` - Octo source code
- `tanks.gif` - Preview image
