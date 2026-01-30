# Architecture

This document describes the system architecture and module organization of chip8-stwo-vm.

## High-Level Overview

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                         CHIP-8 STWO VM ARCHITECTURE                          │
└──────────────────────────────────────────────────────────────────────────────┘

                              ┌─────────────────┐
                              │    ROM File     │
                              │   (*.ch8)       │
                              └────────┬────────┘
                                       │
                    ┌──────────────────┼──────────────────┐
                    │                  │                  │
                    ▼                  ▼                  ▼
           ┌────────────────┐  ┌────────────────┐  ┌────────────────┐
           │  run command   │  │  play command  │  │  verify only   │
           │  (headless)    │  │  (interactive) │  │                │
           └───────┬────────┘  └───────┬────────┘  └───────┬────────┘
                   │                   │                   │
                   └─────────┬─────────┘                   │
                             │                             │
                             ▼                             │
                    ┌────────────────┐                     │
                    │   CHIP-8 VM    │                     │
                    │   Execution    │                     │
                    └───────┬────────┘                     │
                            │                              │
                            ▼                              │
                    ┌────────────────┐                     │
                    │   Execution    │◄────────────────────┘
                    │     Trace      │
                    └───────┬────────┘
                            │
            ┌───────────────┼───────────────┐
            │               │               │
            ▼               ▼               ▼
   ┌────────────────┐ ┌────────────────┐ ┌────────────────┐
   │    Native      │ │   ZK Proof     │ │    Proof       │
   │  Verification  │ │   Generation   │ │  Verification  │
   │   (verify.rs)  │ │  (prove.rs)    │ │  (verify.rs)   │
   └────────────────┘ └───────┬────────┘ └────────────────┘
                              │                   ▲
                              ▼                   │
                       ┌────────────┐             │
                       │   Proof    │─────────────┘
                       │ (proof.bin)│
                       └────────────┘
```

## Module Structure

```
src/
├── lib.rs              # Crate root, module exports
├── main.rs             # CLI binary (run/play commands)
│
├── chip8/              # CHIP-8 Virtual Machine
│   ├── mod.rs          # Module exports, Chip8 struct
│   ├── config.rs       # Quirk flags (Chip8Config)
│   ├── state.rs        # CPU registers, stack (Chip8State)
│   ├── memory.rs       # 4KB/64KB RAM, font data
│   ├── display.rs      # 64x32 or 128x64 framebuffer, 2 planes
│   ├── instr.rs        # Instruction decoding (DecodedInstr)
│   ├── vm.rs           # Execution core (step function)
│   ├── witness.rs      # Per-step witness events
│   └── rng.rs          # XorShift32 deterministic PRNG
│
├── trace/              # Execution Trace Generation
│   └── mod.rs          # Trace, TraceRow, InputRecording
│
├── verify.rs           # Native trace verifier
│
├── ui.rs               # Interactive gameplay (feature: ui)
│
└── prover/             # ZK Proving (feature: stwo)
    ├── mod.rs          # Module exports
    ├── types.rs        # M31, QM31, Claim, Chip8Proof
    ├── columns.rs      # Trace column definitions
    ├── relations.rs    # LogUp lookup relations
    ├── trace_gen.rs    # Trace → columnar format
    ├── interaction.rs  # LogUp interaction traces
    ├── components/     # AIR constraint definitions
    │   ├── mod.rs      # Component registry
    │   ├── cpu/        # CPU execution constraints (42)
    │   ├── memory/     # Memory consistency (4)
    │   └── display/    # Display update constraints (5)
    ├── prove.rs        # Proof generation pipeline
    └── verify.rs       # ZK proof verification
```

## CHIP-8 Virtual Machine

### VM State Model

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                            CHIP-8 STATE MODEL                               │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │                              CPU STATE                               │   │
│  ├─────────────────────────────────────────────────────────────────────┤   │
│  │                                                                     │   │
│  │   Program Counter          Index Register          Stack Pointer    │   │
│  │   ┌────────────┐           ┌────────────┐          ┌─────────┐     │   │
│  │   │ PC: 0x200  │           │ I:  0x0000 │          │ SP: 0   │     │   │
│  │   └────────────┘           └────────────┘          └─────────┘     │   │
│  │        16-bit                   16-bit                4-bit        │   │
│  │                                                                     │   │
│  │   General Registers V0-VF (16 × 8-bit)                             │   │
│  │   ┌────┬────┬────┬────┬────┬────┬────┬────┬────┬────┬────┬────┬────┬────┬────┬────┐
│  │   │ V0 │ V1 │ V2 │ V3 │ V4 │ V5 │ V6 │ V7 │ V8 │ V9 │ VA │ VB │ VC │ VD │ VE │ VF │
│  │   └────┴────┴────┴────┴────┴────┴────┴────┴────┴────┴────┴────┴────┴────┴────┴────┘
│  │                                                           VF = flags register
│  │                                                                     │   │
│  │   Timers (8-bit, decrement @ 60Hz)           Stack (16 × 16-bit)   │   │
│  │   ┌─────────────┬─────────────┐              ┌─────────────────┐   │   │
│  │   │ DT: delay   │ ST: sound   │              │ [0]: 0x0000     │   │   │
│  │   │     timer   │     timer   │              │ [1]: 0x0000     │   │   │
│  │   └─────────────┴─────────────┘              │      ...        │   │   │
│  │                                              │ [15]: 0x0000    │   │   │
│  │                                              └─────────────────┘   │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │                              MEMORY                                  │   │
│  ├─────────────────────────────────────────────────────────────────────┤   │
│  │                                                                     │   │
│  │   Standard CHIP-8: 4KB         XO-CHIP: 64KB                        │   │
│  │                                                                     │   │
│  │   0x000 ┌──────────────────┐   0x0000 ┌──────────────────┐         │   │
│  │         │ Reserved (80B)   │          │ Reserved (80B)   │         │   │
│  │   0x050 ├──────────────────┤   0x0050 ├──────────────────┤         │   │
│  │         │ Font Data (80B)  │          │ Font Data (80B)  │         │   │
│  │   0x0A0 ├──────────────────┤   0x00A0 ├──────────────────┤         │   │
│  │         │ Reserved (352B)  │          │ Hi-Res Font      │         │   │
│  │   0x200 ├──────────────────┤   0x0200 ├──────────────────┤         │   │
│  │         │                  │          │                  │         │   │
│  │         │   ROM + RAM      │          │   ROM + RAM      │         │   │
│  │         │   (3,584 bytes)  │          │   (65,024 bytes) │         │   │
│  │         │                  │          │                  │         │   │
│  │   0xFFF └──────────────────┘   0xFFFF └──────────────────┘         │   │
│  │                                                                     │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │                              DISPLAY                                 │   │
│  ├─────────────────────────────────────────────────────────────────────┤   │
│  │                                                                     │   │
│  │   Standard (64×32):              Hi-Res (128×64):                   │   │
│  │   ┌────────────────────────┐    ┌────────────────────────────────┐ │   │
│  │   │████████████████████████│    │████████████████████████████████│ │   │
│  │   │██  CHIP-8 Display   ███│    │████                        ████│ │   │
│  │   │██   64 × 32 pixels  ███│    │████  SUPER-CHIP / XO-CHIP  ████│ │   │
│  │   │██    1-bit color    ███│    │████    128 × 64 pixels     ████│ │   │
│  │   │████████████████████████│    │████     2 color planes     ████│ │   │
│  │   └────────────────────────┘    │████████████████████████████████│ │   │
│  │        32 rows                  └────────────────────────────────┘ │   │
│  │                                       64 rows                      │   │
│  │                                                                     │   │
│  │   XO-CHIP 2-Plane Colors:                                          │   │
│  │   ┌───────┬───────┬───────┬───────┐                                │   │
│  │   │ 0: Off│ 1:Grn │ 2:Red │ 3:Yel │                                │   │
│  │   │ (both │(plane │(plane │ (both │                                │   │
│  │   │  off) │  0)   │  1)   │  on)  │                                │   │
│  │   └───────┴───────┴───────┴───────┘                                │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │                           INPUT & RNG                                │   │
│  ├─────────────────────────────────────────────────────────────────────┤   │
│  │                                                                     │   │
│  │   Keypad (16 keys):              RNG (XorShift32):                  │   │
│  │   ┌───┬───┬───┬───┐              ┌─────────────────┐               │   │
│  │   │ 1 │ 2 │ 3 │ C │              │ state: u32      │               │   │
│  │   ├───┼───┼───┼───┤              │                 │               │   │
│  │   │ 4 │ 5 │ 6 │ D │              │ Deterministic   │               │   │
│  │   ├───┼───┼───┼───┤              │ given seed      │               │   │
│  │   │ 7 │ 8 │ 9 │ E │              └─────────────────┘               │   │
│  │   ├───┼───┼───┼───┤                                                │   │
│  │   │ A │ 0 │ B │ F │              key_mask: u16 (bit per key)       │   │
│  │   └───┴───┴───┴───┘                                                │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Instruction Execution Cycle

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        INSTRUCTION EXECUTION CYCLE                          │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  STEP 1: FETCH                                                      │   │
│   │                                                                     │   │
│   │  Memory:  ... │ 0x60 │ 0x05 │ ...     PC = 0x200                   │   │
│   │                  ▲      ▲                                          │   │
│   │                  │      │                                          │   │
│   │              PC ─┘  PC+1─┘                                          │   │
│   │                                                                     │   │
│   │  opcode = (mem[PC] << 8) | mem[PC+1] = 0x6005                      │   │
│   │                                                                     │   │
│   │  Witness records: MemOp::Read(0x200, 0x60)                         │   │
│   │                   MemOp::Read(0x201, 0x05)                         │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                      │                                      │
│                                      ▼                                      │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  STEP 2: DECODE                                                     │   │
│   │                                                                     │   │
│   │  opcode = 0x6005                                                    │   │
│   │                                                                     │   │
│   │  ┌─────┬─────┬─────┬─────┐                                         │   │
│   │  │  6  │  0  │  0  │  5  │   Nibbles                               │   │
│   │  └──┬──┴──┬──┴──┬──┴──┬──┘                                         │   │
│   │     │     │     └─────┼──────  n   = 0x5  (4 bits)                 │   │
│   │     │     │           │                                            │   │
│   │     │     └───────────┼──────  y   = 0x0  (4 bits)                 │   │
│   │     │                 │                                            │   │
│   │     └─────────────────┼──────  x   = 0x0  (4 bits)                 │   │
│   │                       │                                            │   │
│   │     n1 = 0x6 ─────────┘        kk  = 0x05 (8 bits)                 │   │
│   │                                nnn = 0x005 (12 bits)               │   │
│   │                                                                     │   │
│   │  Instruction: LD V0, 0x05  (Set V0 = 5)                            │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                      │                                      │
│                                      ▼                                      │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  STEP 3: EXECUTE                                                    │   │
│   │                                                                     │   │
│   │  Before:  V0 = 0x00, PC = 0x200                                    │   │
│   │                                                                     │   │
│   │  Operation: V[x] = kk                                              │   │
│   │             V[0] = 0x05                                            │   │
│   │                                                                     │   │
│   │  After:   V0 = 0x05, PC = 0x202                                    │   │
│   │                                                                     │   │
│   │  Witness records: outcome = Continue                               │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                      │                                      │
│                                      ▼                                      │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │  STEP 4: TIMERS (if tick_timer = true)                              │   │
│   │                                                                     │   │
│   │  if DT > 0: DT -= 1                                                │   │
│   │  if ST > 0: ST -= 1                                                │   │
│   │                                                                     │   │
│   │  Timer ticks occur at 60Hz (once per frame in interactive mode)    │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Example: Drawing a Sprite

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        SPRITE DRAWING EXAMPLE (Dxyn)                        │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Instruction: D015  (DRW V0, V1, 5)                                        │
│  V0 = 10, V1 = 5, I = 0x300                                                │
│                                                                             │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │  STEP 1: Read 5 bytes of sprite data from memory[I]                 │   │
│  │                                                                     │   │
│  │  Memory at 0x300:                                                   │   │
│  │  ┌──────┬────────────┬──────────────────────────────────────────┐  │   │
│  │  │ Addr │ Byte (hex) │ Binary            → Pixels               │  │   │
│  │  ├──────┼────────────┼──────────────────────────────────────────┤  │   │
│  │  │ 0300 │    0xF0    │ 1111 0000         → ████░░░░             │  │   │
│  │  │ 0301 │    0x90    │ 1001 0000         → █░░█░░░░             │  │   │
│  │  │ 0302 │    0xF0    │ 1111 0000         → ████░░░░             │  │   │
│  │  │ 0303 │    0x90    │ 1001 0000         → █░░█░░░░             │  │   │
│  │  │ 0304 │    0x90    │ 1001 0000         → █░░█░░░░             │  │   │
│  │  └──────┴────────────┴──────────────────────────────────────────┘  │   │
│  │                                                                     │   │
│  │  Witness records: MemOp::Read(0x300, 0xF0)                         │   │
│  │                   MemOp::Read(0x301, 0x90)  ...etc                 │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │  STEP 2: XOR sprite onto display at (V0, V1) = (10, 5)              │   │
│  │                                                                     │   │
│  │  Display before (empty):          Display after:                    │   │
│  │                                                                     │   │
│  │      x=10                              x=10                         │   │
│  │        ↓                                 ↓                          │   │
│  │  y=5 → ░░░░░░░░░░░░░░░░         y=5 → ░░████░░░░░░░░                │   │
│  │  y=6 → ░░░░░░░░░░░░░░░░         y=6 → ░░█░░█░░░░░░░░                │   │
│  │  y=7 → ░░░░░░░░░░░░░░░░    →    y=7 → ░░████░░░░░░░░                │   │
│  │  y=8 → ░░░░░░░░░░░░░░░░         y=8 → ░░█░░█░░░░░░░░                │   │
│  │  y=9 → ░░░░░░░░░░░░░░░░         y=9 → ░░█░░█░░░░░░░░                │   │
│  │                                                                     │   │
│  │  Collision (VF): 0 (no pixels were turned OFF)                     │   │
│  │                                                                     │   │
│  │  Witness records: PixelOp(10, 5), PixelOp(11, 5), PixelOp(12, 5),  │   │
│  │                   PixelOp(13, 5), PixelOp(10, 6), PixelOp(13, 6),  │   │
│  │                   ... (all toggled pixels)                         │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │  STEP 3: Collision detection via XOR                                │   │
│  │                                                                     │   │
│  │  If we draw the SAME sprite again at (10, 5):                      │   │
│  │                                                                     │   │
│  │  Display before:                  Display after:                    │   │
│  │  y=5 → ░░████░░░░░░░░        y=5 → ░░░░░░░░░░░░░░░░                 │   │
│  │  y=6 → ░░█░░█░░░░░░░░        y=6 → ░░░░░░░░░░░░░░░░                 │   │
│  │  y=7 → ░░████░░░░░░░░   →    y=7 → ░░░░░░░░░░░░░░░░   XOR erases!  │   │
│  │  y=8 → ░░█░░█░░░░░░░░        y=8 → ░░░░░░░░░░░░░░░░                 │   │
│  │  y=9 → ░░█░░█░░░░░░░░        y=9 → ░░░░░░░░░░░░░░░░                 │   │
│  │                                                                     │   │
│  │  Collision (VF): 1 (pixels WERE turned off)                        │   │
│  │                                                                     │   │
│  │  XOR truth table:   0 XOR 0 = 0 (no change)                        │   │
│  │                     0 XOR 1 = 1 (turn on)                          │   │
│  │                     1 XOR 0 = 1 (no change)                        │   │
│  │                     1 XOR 1 = 0 (turn off → collision!)            │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Data Flow

### Execution to Trace

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         EXECUTION TO TRACE FLOW                             │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   ROM Bytes                                                                 │
│       │                                                                     │
│       ▼                                                                     │
│   ┌───────────────────────────────────────────────────────────────────┐    │
│   │                          Chip8::load_rom()                         │    │
│   │                                                                    │    │
│   │   for (i, byte) in rom.iter().enumerate() {                       │    │
│   │       self.mem.write_u8(0x200 + i, *byte);                        │    │
│   │   }                                                                │    │
│   └───────────────────────────────────────────────────────────────────┘    │
│       │                                                                     │
│       ▼                                                                     │
│   ┌───────────────────────────────────────────────────────────────────┐    │
│   │                        Trace::generate()                           │    │
│   │                                                                    │    │
│   │   loop {                                                          │    │
│   │       let state_before = vm.state.clone();                        │    │
│   │       let rng_before = vm.rng_state();                            │    │
│   │       let opcode = vm.mem.read_u16_be(vm.state.pc);               │    │
│   │                                                                    │    │
│   │       let mut witness = StepWitness::default();                   │    │
│   │       let outcome = vm.step(timer_tick, Some(&mut witness));      │    │
│   │                                                                    │    │
│   │       trace.rows.push(TraceRow {                                  │    │
│   │           step, opcode, state_before, rng_state_before,           │    │
│   │           witness, outcome                                        │    │
│   │       });                                                          │    │
│   │                                                                    │    │
│   │       if outcome == Halt || step >= max_steps { break; }          │    │
│   │   }                                                                │    │
│   └───────────────────────────────────────────────────────────────────┘    │
│       │                                                                     │
│       ▼                                                                     │
│   ┌───────────────────────────────────────────────────────────────────┐    │
│   │                              Trace                                 │    │
│   │                                                                    │    │
│   │   rows: [                                                         │    │
│   │     TraceRow { step: 0, opcode: 0x6005, state_before: {...},     │    │
│   │                witness: { mem_ops: [R(0x200), R(0x201)], ...} }, │    │
│   │     TraceRow { step: 1, opcode: 0xA300, ... },                   │    │
│   │     TraceRow { step: 2, opcode: 0xD015, ... },                   │    │
│   │     ...                                                           │    │
│   │   ]                                                               │    │
│   │   final_state: Chip8State { pc: 0x234, v: [...], ... }           │    │
│   │   config: Chip8Config { ... }                                     │    │
│   │   seed: 0xC0FFEE                                                  │    │
│   └───────────────────────────────────────────────────────────────────┘    │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Native Verification Flow

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        NATIVE VERIFICATION FLOW                             │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Inputs: ROM bytes, Trace                                                   │
│                                                                             │
│  ┌──────────────────────────────────────────────────────────────────────┐  │
│  │  1. Create fresh VM with same config and seed                        │  │
│  │                                                                      │  │
│  │     let mut vm = Chip8::with_seed(trace.cfg, trace.seed);           │  │
│  │     vm.load_rom(rom);                                               │  │
│  └──────────────────────────────────────────────────────────────────────┘  │
│                                      │                                      │
│                                      ▼                                      │
│  ┌──────────────────────────────────────────────────────────────────────┐  │
│  │  2. For each TraceRow:                                               │  │
│  │                                                                      │  │
│  │     ┌──────────────────────────────────────────────────────────────┐│  │
│  │     │  a) Apply key mask from witness                              ││  │
│  │     │     apply_key_mask(&mut vm, row.witness.key_mask);           ││  │
│  │     └──────────────────────────────────────────────────────────────┘│  │
│  │                                      │                               │  │
│  │                                      ▼                               │  │
│  │     ┌──────────────────────────────────────────────────────────────┐│  │
│  │     │  b) Verify pre-state matches                                 ││  │
│  │     │     assert_eq!(vm.state, row.state_before);                  ││  │
│  │     │     assert_eq!(vm.rng_state(), row.rng_state_before);        ││  │
│  │     │     assert_eq!(vm.mem.read_u16_be(vm.state.pc), row.opcode); ││  │
│  │     └──────────────────────────────────────────────────────────────┘│  │
│  │                                      │                               │  │
│  │                                      ▼                               │  │
│  │     ┌──────────────────────────────────────────────────────────────┐│  │
│  │     │  c) Execute instruction with fresh witness                   ││  │
│  │     │     let mut fresh_wit = StepWitness::default();              ││  │
│  │     │     let outcome = vm.step(row.witness.timer_tick,            ││  │
│  │     │                           Some(&mut fresh_wit));             ││  │
│  │     └──────────────────────────────────────────────────────────────┘│  │
│  │                                      │                               │  │
│  │                                      ▼                               │  │
│  │     ┌──────────────────────────────────────────────────────────────┐│  │
│  │     │  d) Compare witness and outcome                              ││  │
│  │     │     assert_eq!(outcome, row.outcome);                        ││  │
│  │     │     assert_eq!(fresh_wit.mem_ops, row.witness.mem_ops);      ││  │
│  │     │     assert_eq!(fresh_wit.pixel_ops, row.witness.pixel_ops);  ││  │
│  │     │     assert_eq!(fresh_wit.rng_byte, row.witness.rng_byte);    ││  │
│  │     └──────────────────────────────────────────────────────────────┘│  │
│  └──────────────────────────────────────────────────────────────────────┘  │
│                                      │                                      │
│                                      ▼                                      │
│  ┌──────────────────────────────────────────────────────────────────────┐  │
│  │  3. Verify final state matches                                       │  │
│  │                                                                      │  │
│  │     assert_eq!(vm.state, trace.final_state);                        │  │
│  │     assert_eq!(vm.rng_state(), trace.final_rng_state);              │  │
│  └──────────────────────────────────────────────────────────────────────┘  │
│                                      │                                      │
│                                      ▼                                      │
│                              ✓ Trace Valid                                  │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Design Principles

### Determinism

Every aspect of execution is deterministic given the same inputs:

| Input | Source | Purpose |
|-------|--------|---------|
| ROM bytes | File | Program code and data |
| RNG seed | CLI `--seed` | Initial random state |
| Key inputs | Witness `key_mask` | Keyboard state per step |
| Timer ticks | Witness `timer_tick` | When 60Hz tick occurs |

This determinism is essential for zkVM: the prover and verifier must agree on exactly what happened.

### Witness Completeness

The witness captures ALL external inputs and non-deterministic choices:

```
┌──────────────────────────────────────────────────────────────────────────┐
│                        WITNESS COMPLETENESS                              │
├──────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│  StepWitness {                                                           │
│      mem_ops: Vec<MemOp>,       // Every memory read/write              │
│      pixel_ops: Vec<PixelOp>,   // Every pixel toggled                  │
│      rng_byte: Option<u8>,      // RNG output (Cxkk only)               │
│      key_mask: u16,             // Keyboard state                       │
│      key_consumed: Option<u8>,  // Key index (Fx0A completion)          │
│      timer_tick: bool,          // Whether timers decremented           │
│  }                                                                       │
│                                                                          │
│  Why each field matters:                                                 │
│                                                                          │
│  • mem_ops: Proves memory reads returned correct values                  │
│  • pixel_ops: Proves display changes are valid                          │
│  • rng_byte: Proves random value came from deterministic RNG            │
│  • key_mask: Proves input-dependent branches were correct               │
│  • key_consumed: Proves Fx0A correctly stored the pressed key           │
│  • timer_tick: Proves timer decrements happened at correct times        │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
```

### Separation of Concerns

```
┌──────────────────────────────────────────────────────────────────────────┐
│                        SEPARATION OF CONCERNS                            │
├──────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│  ┌─────────────┐                                                        │
│  │   chip8     │  Pure CHIP-8 semantics                                 │
│  │   module    │  No proving or verification logic                      │
│  │             │  Can be used standalone                                │
│  └──────┬──────┘                                                        │
│         │                                                                │
│         ▼                                                                │
│  ┌─────────────┐                                                        │
│  │   trace     │  Witness capture during execution                      │
│  │   module    │  TraceRow generation                                   │
│  │             │  Input recording for replay                            │
│  └──────┬──────┘                                                        │
│         │                                                                │
│         ├────────────────┐                                              │
│         │                │                                              │
│         ▼                ▼                                              │
│  ┌─────────────┐  ┌─────────────┐                                       │
│  │   verify    │  │   prover    │                                       │
│  │   module    │  │   module    │                                       │
│  │             │  │             │                                       │
│  │  Rust-based │  │ STWO-based  │                                       │
│  │  replay     │  │ ZK proving  │                                       │
│  └─────────────┘  └─────────────┘                                       │
│                                                                          │
│  Each layer can be tested independently.                                │
│  The prover mirrors verify logic in algebraic constraints.              │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
```

## Memory Layout Details

### Standard CHIP-8 (4KB)

| Range | Size | Purpose |
|-------|------|---------|
| `0x000-0x04F` | 80 bytes | Reserved (original interpreter) |
| `0x050-0x09F` | 80 bytes | Built-in font sprites (0-F, 5 bytes each) |
| `0x0A0-0x1FF` | 352 bytes | Reserved |
| `0x200-0xFFF` | 3,584 bytes | Program ROM and working RAM |

### XO-CHIP (64KB)

| Range | Size | Purpose |
|-------|------|---------|
| `0x0000-0x004F` | 80 bytes | Reserved |
| `0x0050-0x009F` | 80 bytes | Standard font (5×4 pixels) |
| `0x00A0-0x01FF` | 352 bytes | Hi-res font (10×8 pixels) |
| `0x0200-0xFFFF` | 65,024 bytes | Program ROM and working RAM |

### Font Data Example

```
Character '0' (5 bytes at 0x050):
┌────────────────────────┐
│  0xF0 = ████░░░░       │  Row 0
│  0x90 = █░░█░░░░       │  Row 1
│  0x90 = █░░█░░░░       │  Row 2
│  0x90 = █░░█░░░░       │  Row 3
│  0xF0 = ████░░░░       │  Row 4
└────────────────────────┘
```

## Execution Outcomes

| Outcome | Condition | Next Action |
|---------|-----------|-------------|
| `Continue` | Normal instruction executed | Proceed to next step |
| `WaitForKey` | `Fx0A` waiting for key press + release | Repeat same PC until key released |
| `Halt` | Encountered `0x0000` opcode | Stop execution |

The `WaitForKey` outcome implements COSMAC VIP behavior: the instruction waits for a key to be pressed AND released before storing the key and advancing PC.
