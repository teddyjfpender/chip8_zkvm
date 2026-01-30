# Snake

A classic snake game for CHIP-8.

## Controls

| Action | CHIP-8 Key | Keyboard |
|--------|------------|----------|
| Move Up | 5 | **W** |
| Move Left | 7 | **A** |
| Move Down | 8 | **S** |
| Move Right | 9 | **D** |

## How to Play

```bash
# Play interactively
cargo run --features ui --release -- play roms/snake/snake.ch8

# Play and generate ZK proof
cargo run --features "ui,stwo" --release -- play roms/snake/snake.ch8 --prove
```

## Gameplay

- Control the snake using WASD keys
- Eat food to grow longer
- Avoid hitting walls and yourself
- Try to get the highest score!

## Source

The `.8o` file contains the Octo source code.
