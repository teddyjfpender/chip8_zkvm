# chip8-stwo-vm

A CHIP-8 interpreter with a *trace (witness) format* and a deterministic *native trace verifier*.

This repository is intended as a stepping stone toward a STWO-based zkVM for CHIP-8 in the style of [stark-v](https://github.com/AntoineFONDEUR/stark-v):

- `chip8` module: a fairly complete CHIP-8 CPU + memory + display implementation.
- `trace` module: records per-instruction witness events (memory ops, display pixel toggles, RNG byte, key mask, timer ticks).
- `verify` module: replays a trace against a ROM and checks every step is consistent.

In a real zkVM, the `verify` logic is what you would express as AIR constraints.  
An **optional** (feature-gated) `stwo_air` module is provided as a scaffold.

## Quick start

```bash
cargo run --release -- run roms/demo.ch8 --steps 32 --seed 123 --verify
```

### Notes

- CHIP-8 has several well-known "quirks" (shift instructions and whether `Fx55/Fx65` increment `I`). See `src/chip8/config.rs`.
- Timers (`DT`/`ST`) are treated as *explicit witness* by default (`TimerTickPolicy::Explicit`): the caller decides when a 60Hz tick occurs.

## STWO integration

Enable with:

```bash
cargo build --features stwo
```

The `stwo_air` module is currently a **scaffold** (it compiles only once you complete the AIR and hook it into STWO's proving pipeline).

