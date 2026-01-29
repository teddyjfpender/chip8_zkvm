# API Reference

This document provides a reference for the public API of chip8-stwo-vm.

## Module: `chip8`

### `Chip8`

The main interpreter struct.

```rust
pub struct Chip8 {
    pub cfg: Chip8Config,
    pub state: Chip8State,
    pub mem: Memory,
    pub display: Display,
    // private: keys, rng
}
```

#### Constructor Methods

```rust
// Create VM with default RNG seed
pub fn new(cfg: Chip8Config) -> Self

// Create VM with specific RNG seed
pub fn with_seed(cfg: Chip8Config, seed: u32) -> Self
```

#### State Methods

```rust
// Reset CPU state (memory preserved)
pub fn reset(&mut self)

// Load ROM into memory and reset
pub fn load_rom(&mut self, rom: &[u8])

// Set key state (0-15)
pub fn set_key(&mut self, key: u8, pressed: bool)

// Get 16-bit key mask
pub fn key_mask(&self) -> u16

// Get RNG state
pub fn rng_state(&self) -> u32

// Set RNG state
pub fn set_rng_state(&mut self, state: u32)
```

#### Execution Methods

```rust
// Execute single instruction
pub fn step(
    &mut self,
    timer_tick: bool,
    witness: Option<&mut StepWitness>
) -> Result<StepOutcome, String>

// Execute up to max_steps
pub fn run(&mut self, max_steps: usize) -> Result<usize, String>
```

### `Chip8Config`

Configuration flags.

```rust
pub struct Chip8Config {
    pub shift_uses_vy: bool,
    pub load_store_increments_i: bool,
    pub set_vf_on_i_overflow: bool,
    pub timer_tick_policy: TimerTickPolicy,
}

impl Default for Chip8Config
```

### `TimerTickPolicy`

Timer update mode.

```rust
pub enum TimerTickPolicy {
    Explicit,
    EveryInstruction,
}
```

### `Chip8State`

CPU register state.

```rust
pub struct Chip8State {
    pub pc: u16,           // Program counter
    pub i: u16,            // Index register
    pub v: [u8; 16],       // General registers
    pub sp: u8,            // Stack pointer
    pub stack: [u16; 16],  // Call stack
    pub dt: u8,            // Delay timer
    pub st: u8,            // Sound timer
}

impl Default for Chip8State  // pc = 0x200, all else 0
impl Clone, Debug, Eq, PartialEq for Chip8State
```

### `StepOutcome`

Instruction execution result.

```rust
pub enum StepOutcome {
    Continue,    // Normal execution
    WaitForKey,  // Blocked on Fx0A
    Halt,        // Encountered 0x0000
}

impl Clone, Copy, Debug, Eq, PartialEq for StepOutcome
```

### `Memory`

4KiB memory.

```rust
pub struct Memory { /* private */ }

pub const MEM_SIZE: usize = 4096;
pub const PROGRAM_START: u16 = 0x200;
pub const FONT_START: u16 = 0x050;

impl Memory {
    pub fn load_font_set(&mut self)
    pub fn load_rom(&mut self, rom: &[u8])
    pub fn read_u8(&self, addr: u16) -> u8
    pub fn write_u8(&mut self, addr: u16, value: u8)
    pub fn read_u16_be(&self, addr: u16) -> u16
    pub fn bytes(&self) -> &[u8; MEM_SIZE]
}

impl Default for Memory
```

### `Display`

64x32 monochrome display.

```rust
pub struct Display { /* private */ }

pub const WIDTH: usize = 64;
pub const HEIGHT: usize = 32;

impl Display {
    pub fn clear(&mut self)
    pub fn rows(&self) -> &[u64; HEIGHT]
    pub fn get(&self, x: usize, y: usize) -> bool
    pub fn set(&mut self, x: usize, y: usize, v: bool)
    pub fn xor_pixel(&mut self, x: usize, y: usize) -> bool
    pub fn draw_sprite(
        &mut self,
        x: u8,
        y: u8,
        sprite: &[u8],
        toggled: &mut Vec<(u8, u8)>
    ) -> bool
}

impl Default for Display
impl Clone, Debug, Eq, PartialEq for Display
```

### `StepWitness`

Per-instruction witness data.

```rust
pub struct StepWitness {
    pub mem_ops: Vec<MemOp>,
    pub pixel_ops: Vec<PixelOp>,
    pub rng_byte: Option<u8>,
    pub key_mask: u16,
    pub key_consumed: Option<u8>,
    pub timer_tick: bool,
}

impl StepWitness {
    pub fn clear(&mut self)
    pub fn record_read(&mut self, addr: u16, value: u8)
    pub fn record_write(&mut self, addr: u16, value: u8)
    pub fn record_pixel(&mut self, x: u8, y: u8)
}

impl Default for StepWitness
impl Clone, Debug for StepWitness
```

### `MemOp`

Memory operation record.

```rust
pub struct MemOp {
    pub kind: MemOpKind,
    pub addr: u16,
    pub value: u8,
}

pub enum MemOpKind {
    Read,
    Write,
}
```

### `PixelOp`

Pixel toggle record.

```rust
pub struct PixelOp {
    pub x: u8,
    pub y: u8,
}
```

### `DecodedInstr`

Decoded instruction fields.

```rust
pub struct DecodedInstr {
    pub opcode: u16,
    pub n1: u8,
    pub x: u8,
    pub y: u8,
    pub n: u8,
    pub kk: u8,
    pub nnn: u16,
}

pub fn decode(opcode: u16) -> DecodedInstr
```

---

## Module: `trace`

### `Trace`

Complete execution trace.

```rust
pub struct Trace {
    pub cfg: Chip8Config,
    pub seed: u32,
    pub rows: Vec<TraceRow>,
    pub final_state: Chip8State,
    pub final_rng_state: u32,
}

impl Trace {
    pub fn generate(
        vm: &mut Chip8,
        max_steps: usize,
        seed: u32
    ) -> Result<Self, String>
}

impl Clone, Debug for Trace
```

### `TraceRow`

Single instruction trace record.

```rust
pub struct TraceRow {
    pub step: u64,
    pub opcode: u16,
    pub state_before: Chip8State,
    pub rng_state_before: u32,
    pub witness: StepWitness,
    pub outcome: StepOutcome,
}

impl Clone, Debug for TraceRow
```

---

## Module: `verify`

### `verify_trace`

Verify trace against ROM.

```rust
pub fn verify_trace(rom: &[u8], trace: &Trace) -> Result<(), String>
```

Returns `Ok(())` if trace is valid, `Err(message)` with details on failure.

---

## Module: `prover` (feature: `stwo`)

### `prove_execution`

Generate a ZK proof of execution.

```rust
pub fn prove_execution(trace: &Trace, rom: &[u8]) -> Result<Chip8Proof, ProverError>
```

### `verify_proof`

Verify a ZK proof.

```rust
pub fn verify_proof(proof: &Chip8Proof, rom: &[u8]) -> Result<(), ProverError>
```

### `Chip8Proof`

Complete proof structure.

```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chip8Proof {
    pub public_data: PublicData,
    pub claim: Claim,
    pub interaction_claim: InteractionClaim,
    pub stark_proof_bytes: Vec<u8>,
    pub pow_nonce: u64,
}
```

### `PublicData`

Public inputs committed in the proof.

```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicData {
    pub initial_pc: u16,
    pub final_pc: u16,
    pub num_steps: u64,
    pub initial_registers: [u8; 16],
    pub final_registers: [u8; 16],
    pub initial_i: u16,
    pub final_i: u16,
    pub rom_commitment: [u8; 32],
    pub rng_seed: u32,
}
```

### `Claim`

Trace size claims.

```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claim {
    pub cpu_log_size: u32,
    pub memory_log_size: u32,
    pub display_log_size: u32,
}
```

### `InteractionClaim`

LogUp interaction sums.

```rust
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InteractionClaim {
    pub memory_sum: (u32, u32, u32, u32),
    pub display_sum: (u32, u32, u32, u32),
}
```

### `ProverError`

Error type for proving operations.

```rust
#[derive(Debug, Clone)]
pub enum ProverError {
    InvalidTrace(String),
    Verification(String),
    Serialization(String),
}
```

### Field Types

```rust
// Re-exported from STWO
pub type M31 = stwo::core::fields::m31::M31;
pub type QM31 = stwo::core::fields::qm31::QM31;
```

---

## CLI Usage

```
chip8-stwo-vm run <rom.ch8> [OPTIONS]

OPTIONS:
    --steps N      Execute N instructions (default: 1000)
    --seed S       RNG seed (default: 0xC0FFEE)
    --verify       Verify trace after execution (native verifier)
    --prove        Generate ZK proof (requires --features stwo)
    --proof FILE   Write proof to FILE (default: proof.bin)
```

### Examples

```bash
# Native execution only
cargo run -- run roms/demo.ch8 --steps 100

# With native verification
cargo run -- run roms/demo.ch8 --steps 100 --verify

# With ZK proving
cargo run --features stwo -- run roms/demo.ch8 --steps 100 --prove

# Both verification modes
cargo run --features stwo -- run roms/demo.ch8 --steps 100 --verify --prove

# Custom proof output
cargo run --features stwo -- run roms/demo.ch8 --steps 100 --prove --proof my_proof.bin
```
