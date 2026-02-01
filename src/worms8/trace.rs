//! WORMS-8 Execution Trace - Recording for ZK proof generation.
//!
//! Captures all state changes during execution for deterministic replay
//! and zero-knowledge proof generation.

use super::state::Worms8State;
use super::terrain::Material;

/// Memory operation kinds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemOpKind {
    /// Read from memory.
    Read,
    /// Write to memory.
    Write,
}

/// A memory operation record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemOp {
    /// Operation kind.
    pub kind: MemOpKind,
    /// Memory address.
    pub addr: u32,
    /// Value read or written.
    pub value: u8,
}

/// Display operation kinds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DisplayOp {
    /// Clear display to color.
    Clear { color: u8 },
    /// Set single pixel.
    SetPixel { x: u16, y: u16, color: u8 },
    /// Draw line.
    Line { x1: i16, y1: i16, x2: i16, y2: i16, color: u8 },
    /// Draw filled rectangle.
    Rect { x: u16, y: u16, w: u16, h: u16, color: u8 },
    /// Draw circle.
    Circle { cx: i16, cy: i16, radius: i16, color: u8 },
    /// Flood fill.
    Fill { x: u16, y: u16, color: u8, pixels_changed: u32 },
    /// Blit sprite.
    Blit { x: u16, y: u16, w: u8, h: u8, src_addr: u32 },
    /// Set palette entry.
    SetPalette { index: u8, r: u8, g: u8, b: u8 },
}

/// Terrain modification operations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TerrainOp {
    /// Destroy terrain in circle.
    Explode { cx: i16, cy: i16, radius: i16, pixels_destroyed: u32 },
    /// Collapse terrain column.
    Collapse { x: u16, pixels_moved: u32 },
    /// Set terrain pixel.
    #[allow(dead_code)]
    SetTerrain { x: u16, y: u16, material: Material },
    /// Sample terrain (read material type).
    Sample { x: i16, y: i16, material: u8 },
    /// Modify terrain pixel directly.
    Modify { x: i16, y: i16, material: u8 },
}

/// Physics simulation operations.
#[derive(Clone, Debug, PartialEq)]
pub struct PhysicsOp {
    /// Entity type (0=projectile, 1=worm).
    pub entity_type: u8,
    /// Entity ID.
    pub entity_id: u8,
    /// Start position.
    pub from_x: i16,
    pub from_y: i16,
    /// End position.
    pub to_x: i16,
    pub to_y: i16,
    /// Collision occurred.
    pub collision: bool,
}

/// Random number generation record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RngOp {
    /// RNG state before.
    pub state_before: u32,
    /// RNG state after.
    pub state_after: u32,
    /// Output value.
    pub output: u32,
}

/// Input event record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputOp {
    /// Frame number.
    pub frame: u64,
    /// Key mask (16 bits, one per key).
    pub key_mask: u16,
    /// Game input command (if any).
    pub command: Option<u8>,
}

/// Proof verification operation record.
///
/// Records when the VM executes a proof verification opcode,
/// enabling recursive proof chaining where verification is
/// part of the proven execution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProofOp {
    /// Verify a previous epoch's proof commitment.
    VerifyCommitment {
        /// The commitment hash that was checked (32 bytes).
        commitment: [u8; 32],
        /// Expected hash from the proof context.
        expected: [u8; 32],
        /// Whether verification succeeded.
        success: bool,
    },
    /// State hash computation at epoch boundary.
    StateHash {
        /// The computed state hash.
        hash: [u8; 32],
        /// Memory address where hash was stored/compared.
        addr: u32,
    },
    /// Epoch boundary marker.
    EpochBoundary {
        /// Previous epoch ID.
        from_epoch: u32,
        /// New epoch ID.
        to_epoch: u32,
        /// Turn number at boundary.
        turn: u32,
    },
}

/// Single step witness (all operations in one instruction/frame).
#[derive(Clone, Debug)]
pub struct StepWitness {
    /// Step number in trace.
    pub step_number: u64,
    /// CPU state before this step.
    pub state_before: Worms8State,
    /// Opcode executed.
    pub opcode: u16,
    /// Turn number this step belongs to (for epoch filtering).
    pub turn_number: u32,
    /// Memory operations.
    pub mem_ops: Vec<MemOp>,
    /// Display operations.
    pub display_ops: Vec<DisplayOp>,
    /// Terrain operations.
    pub terrain_ops: Vec<TerrainOp>,
    /// Physics operations.
    pub physics_ops: Vec<PhysicsOp>,
    /// RNG operations.
    pub rng_ops: Vec<RngOp>,
    /// Input state.
    pub input: Option<InputOp>,
    /// Proof verification operations (for recursive proof chaining).
    pub proof_ops: Vec<ProofOp>,
}

impl Default for StepWitness {
    fn default() -> Self {
        Self {
            step_number: 0,
            state_before: Worms8State::default(),
            opcode: 0,
            turn_number: 0,
            mem_ops: Vec::new(),
            display_ops: Vec::new(),
            terrain_ops: Vec::new(),
            physics_ops: Vec::new(),
            rng_ops: Vec::new(),
            input: None,
            proof_ops: Vec::new(),
        }
    }
}

impl StepWitness {
    /// Create a new empty witness.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a witness with step number and state before.
    pub fn with_state(step_number: u64, state_before: Worms8State) -> Self {
        Self {
            step_number,
            state_before,
            turn_number: 0,
            proof_ops: Vec::new(),
            ..Default::default()
        }
    }

    /// Create a witness with step number, state, and turn number.
    pub fn with_turn(step_number: u64, state_before: Worms8State, turn_number: u32) -> Self {
        Self {
            step_number,
            state_before,
            turn_number,
            proof_ops: Vec::new(),
            ..Default::default()
        }
    }

    /// Record a proof verification operation.
    pub fn record_proof(&mut self, op: ProofOp) {
        self.proof_ops.push(op);
    }

    /// Clear all recorded operations.
    pub fn clear(&mut self) {
        self.opcode = 0;
        self.mem_ops.clear();
        self.display_ops.clear();
        self.terrain_ops.clear();
        self.physics_ops.clear();
        self.rng_ops.clear();
        self.input = None;
        self.proof_ops.clear();
    }

    /// Record a memory read.
    pub fn record_read(&mut self, addr: u32, value: u8) {
        self.mem_ops.push(MemOp {
            kind: MemOpKind::Read,
            addr,
            value,
        });
    }

    /// Record a memory write.
    pub fn record_write(&mut self, addr: u32, value: u8) {
        self.mem_ops.push(MemOp {
            kind: MemOpKind::Write,
            addr,
            value,
        });
    }

    /// Record a display operation.
    pub fn record_display(&mut self, op: DisplayOp) {
        self.display_ops.push(op);
    }

    /// Record a terrain operation.
    pub fn record_terrain(&mut self, op: TerrainOp) {
        self.terrain_ops.push(op);
    }

    /// Record a physics operation.
    pub fn record_physics(&mut self, op: PhysicsOp) {
        self.physics_ops.push(op);
    }

    /// Record RNG usage.
    pub fn record_rng(&mut self, state_before: u32, state_after: u32, output: u32) {
        self.rng_ops.push(RngOp {
            state_before,
            state_after,
            output,
        });
    }

    /// Record input state.
    pub fn record_input(&mut self, frame: u64, key_mask: u16, command: Option<u8>) {
        self.input = Some(InputOp {
            frame,
            key_mask,
            command,
        });
    }

    /// Check if any operations were recorded.
    pub fn has_operations(&self) -> bool {
        !self.mem_ops.is_empty()
            || !self.display_ops.is_empty()
            || !self.terrain_ops.is_empty()
            || !self.physics_ops.is_empty()
            || !self.rng_ops.is_empty()
            || !self.proof_ops.is_empty()
    }

    /// Count total operations.
    pub fn operation_count(&self) -> usize {
        self.mem_ops.len()
            + self.display_ops.len()
            + self.terrain_ops.len()
            + self.physics_ops.len()
            + self.rng_ops.len()
            + self.proof_ops.len()
    }
}

/// Complete execution trace for a game session.
#[derive(Clone, Debug)]
pub struct Trace {
    /// Initial game seed.
    pub seed: u32,
    /// Terrain generation seed.
    pub terrain_seed: u32,
    /// ROM hash (Blake2s).
    pub rom_hash: [u8; 32],
    /// Initial CPU state.
    pub initial_state: Worms8State,
    /// Step witnesses.
    pub steps: Vec<StepWitness>,
    /// Final CPU state.
    pub final_state: Worms8State,
    /// Total frames executed.
    pub total_frames: u64,
    /// Game outcome (winner team, or None for draw).
    pub winner: Option<u8>,
}

impl Trace {
    /// Create a new trace.
    pub fn new(seed: u32, rom_hash: [u8; 32], initial_state: Worms8State) -> Self {
        Self {
            seed,
            terrain_seed: seed, // Default to same as game seed
            rom_hash,
            initial_state: initial_state.clone(),
            steps: Vec::new(),
            final_state: initial_state,
            total_frames: 0,
            winner: None,
        }
    }

    /// Create a new trace with separate terrain seed.
    pub fn with_terrain_seed(seed: u32, terrain_seed: u32, rom_hash: [u8; 32], initial_state: Worms8State) -> Self {
        Self {
            seed,
            terrain_seed,
            rom_hash,
            initial_state: initial_state.clone(),
            steps: Vec::new(),
            final_state: initial_state,
            total_frames: 0,
            winner: None,
        }
    }

    /// Add a step witness and update final state.
    pub fn add_step(&mut self, witness: StepWitness, state_after: Worms8State) {
        self.final_state = state_after;
        self.steps.push(witness);
    }

    /// Add a step witness without updating final state.
    pub fn add_step_only(&mut self, witness: StepWitness) {
        self.steps.push(witness);
    }

    /// Get the number of steps.
    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    /// Get total memory operations.
    pub fn total_mem_ops(&self) -> usize {
        self.steps.iter().map(|s| s.mem_ops.len()).sum()
    }

    /// Get total display operations.
    pub fn total_display_ops(&self) -> usize {
        self.steps.iter().map(|s| s.display_ops.len()).sum()
    }

    /// Get total terrain operations.
    pub fn total_terrain_ops(&self) -> usize {
        self.steps.iter().map(|s| s.terrain_ops.len()).sum()
    }

    /// Finalize the trace.
    pub fn finalize(&mut self, final_state: Worms8State, frames: u64, winner: Option<u8>) {
        self.final_state = final_state;
        self.total_frames = frames;
        self.winner = winner;
    }

    /// Compute a simple hash of the trace for verification.
    pub fn compute_hash(&self) -> [u8; 32] {
        // Simple hash combining key trace data
        let mut hash = [0u8; 32];

        // Mix in seed
        let seed_bytes = self.seed.to_le_bytes();
        for (i, &b) in seed_bytes.iter().enumerate() {
            hash[i] ^= b;
        }

        // Mix in rom hash
        for (i, &b) in self.rom_hash.iter().enumerate() {
            hash[i] ^= b;
        }

        // Mix in step count
        let step_bytes = (self.steps.len() as u32).to_le_bytes();
        for (i, &b) in step_bytes.iter().enumerate() {
            hash[4 + i] ^= b;
        }

        // Mix in final PC
        let pc_bytes = self.final_state.pc.to_le_bytes();
        for (i, &b) in pc_bytes.iter().enumerate() {
            hash[8 + i] ^= b;
        }

        // Mix in total frames
        let frame_bytes = self.total_frames.to_le_bytes();
        for (i, &b) in frame_bytes.iter().enumerate() {
            hash[16 + i] ^= b;
        }

        // Mix in winner
        if let Some(w) = self.winner {
            hash[24] = w;
        }

        hash
    }

    /// Serialize trace to bytes (simple format).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();

        // Header
        bytes.extend_from_slice(b"WORMS8TR"); // Magic
        bytes.push(1); // Version

        // Seed
        bytes.extend_from_slice(&self.seed.to_le_bytes());

        // ROM hash
        bytes.extend_from_slice(&self.rom_hash);

        // Step count
        bytes.extend_from_slice(&(self.steps.len() as u32).to_le_bytes());

        // Total frames
        bytes.extend_from_slice(&self.total_frames.to_le_bytes());

        // Winner
        bytes.push(self.winner.map(|w| w + 1).unwrap_or(0));

        // Final state registers (simplified)
        bytes.extend_from_slice(&self.final_state.pc.to_le_bytes());
        bytes.extend_from_slice(&self.final_state.acc.to_le_bytes());
        for &v in &self.final_state.v {
            bytes.push(v);
        }

        bytes
    }

    /// Deserialize trace header from bytes.
    pub fn from_bytes_header(bytes: &[u8]) -> Result<(u32, [u8; 32], u32), &'static str> {
        if bytes.len() < 54 {
            return Err("Trace too short");
        }

        if &bytes[0..8] != b"WORMS8TR" {
            return Err("Invalid magic");
        }

        if bytes[8] != 1 {
            return Err("Unsupported version");
        }

        let seed = u32::from_le_bytes(bytes[9..13].try_into().unwrap());
        let mut rom_hash = [0u8; 32];
        rom_hash.copy_from_slice(&bytes[13..45]);
        let step_count = u32::from_le_bytes(bytes[45..49].try_into().unwrap());

        Ok((seed, rom_hash, step_count))
    }
}

/// Trace statistics for analysis.
#[derive(Clone, Debug, Default)]
pub struct TraceStats {
    /// Total steps.
    pub steps: usize,
    /// Total memory reads.
    pub mem_reads: usize,
    /// Total memory writes.
    pub mem_writes: usize,
    /// Total display ops.
    pub display_ops: usize,
    /// Total terrain modifications.
    pub terrain_ops: usize,
    /// Total physics updates.
    pub physics_ops: usize,
    /// Total RNG calls.
    pub rng_ops: usize,
    /// Total proof verification operations.
    pub proof_ops: usize,
    /// Unique memory addresses accessed.
    pub unique_addresses: usize,
}

impl TraceStats {
    /// Compute statistics from a trace.
    pub fn from_trace(trace: &Trace) -> Self {
        use std::collections::HashSet;

        let mut stats = Self::default();
        let mut addresses = HashSet::new();

        stats.steps = trace.steps.len();

        for step in &trace.steps {
            for op in &step.mem_ops {
                addresses.insert(op.addr);
                match op.kind {
                    MemOpKind::Read => stats.mem_reads += 1,
                    MemOpKind::Write => stats.mem_writes += 1,
                }
            }
            stats.display_ops += step.display_ops.len();
            stats.terrain_ops += step.terrain_ops.len();
            stats.physics_ops += step.physics_ops.len();
            stats.rng_ops += step.rng_ops.len();
            stats.proof_ops += step.proof_ops.len();
        }

        stats.unique_addresses = addresses.len();
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================================================
    // MemOp tests
    // ========================================================================

    #[test]
    fn test_mem_op_read() {
        let op = MemOp {
            kind: MemOpKind::Read,
            addr: 0x1000,
            value: 0x42,
        };
        assert_eq!(op.kind, MemOpKind::Read);
        assert_eq!(op.addr, 0x1000);
        assert_eq!(op.value, 0x42);
    }

    #[test]
    fn test_mem_op_write() {
        let op = MemOp {
            kind: MemOpKind::Write,
            addr: 0x2000,
            value: 0xFF,
        };
        assert_eq!(op.kind, MemOpKind::Write);
    }

    // ========================================================================
    // DisplayOp tests
    // ========================================================================

    #[test]
    fn test_display_op_clear() {
        let op = DisplayOp::Clear { color: 5 };
        if let DisplayOp::Clear { color } = op {
            assert_eq!(color, 5);
        } else {
            panic!("Wrong variant");
        }
    }

    #[test]
    fn test_display_op_set_pixel() {
        let op = DisplayOp::SetPixel { x: 100, y: 50, color: 7 };
        if let DisplayOp::SetPixel { x, y, color } = op {
            assert_eq!(x, 100);
            assert_eq!(y, 50);
            assert_eq!(color, 7);
        }
    }

    #[test]
    fn test_display_op_line() {
        let op = DisplayOp::Line { x1: 0, y1: 0, x2: 100, y2: 100, color: 15 };
        if let DisplayOp::Line { x1, y1: _, x2: _, y2, color } = op {
            assert_eq!(x1, 0);
            assert_eq!(y2, 100);
            assert_eq!(color, 15);
        }
    }

    // ========================================================================
    // TerrainOp tests
    // ========================================================================

    #[test]
    fn test_terrain_op_explode() {
        let op = TerrainOp::Explode {
            cx: 100,
            cy: 100,
            radius: 30,
            pixels_destroyed: 2800,
        };
        if let TerrainOp::Explode { cx, cy: _, radius, pixels_destroyed } = op {
            assert_eq!(cx, 100);
            assert_eq!(radius, 30);
            assert!(pixels_destroyed > 0);
        }
    }

    #[test]
    fn test_terrain_op_collapse() {
        let op = TerrainOp::Collapse { x: 50, pixels_moved: 20 };
        if let TerrainOp::Collapse { x, pixels_moved } = op {
            assert_eq!(x, 50);
            assert_eq!(pixels_moved, 20);
        }
    }

    // ========================================================================
    // StepWitness tests
    // ========================================================================

    #[test]
    fn test_witness_new() {
        let witness = StepWitness::new();
        assert_eq!(witness.step_number, 0);
        assert_eq!(witness.opcode, 0);
        assert!(!witness.has_operations());
    }

    #[test]
    fn test_witness_record_read() {
        let mut witness = StepWitness::new();
        witness.record_read(0x1000, 0x42);

        assert!(witness.has_operations());
        assert_eq!(witness.mem_ops.len(), 1);
        assert_eq!(witness.mem_ops[0].kind, MemOpKind::Read);
    }

    #[test]
    fn test_witness_record_write() {
        let mut witness = StepWitness::new();
        witness.record_write(0x2000, 0xFF);

        assert_eq!(witness.mem_ops.len(), 1);
        assert_eq!(witness.mem_ops[0].kind, MemOpKind::Write);
    }

    #[test]
    fn test_witness_record_display() {
        let mut witness = StepWitness::new();
        witness.record_display(DisplayOp::Clear { color: 0 });

        assert_eq!(witness.display_ops.len(), 1);
    }

    #[test]
    fn test_witness_record_terrain() {
        let mut witness = StepWitness::new();
        witness.record_terrain(TerrainOp::Sample { x: 10, y: 20, material: 1 });

        assert_eq!(witness.terrain_ops.len(), 1);
    }

    #[test]
    fn test_witness_record_rng() {
        let mut witness = StepWitness::new();
        witness.record_rng(12345, 67890, 42);

        assert_eq!(witness.rng_ops.len(), 1);
        assert_eq!(witness.rng_ops[0].output, 42);
    }

    #[test]
    fn test_witness_record_input() {
        let mut witness = StepWitness::new();
        witness.record_input(100, 0x0001, Some(5));

        assert!(witness.input.is_some());
        let input = witness.input.as_ref().unwrap();
        assert_eq!(input.frame, 100);
        assert_eq!(input.key_mask, 0x0001);
    }

    #[test]
    fn test_witness_clear() {
        let mut witness = StepWitness::new();
        witness.record_read(0x1000, 0x42);
        witness.record_display(DisplayOp::Clear { color: 0 });

        witness.clear();

        assert!(!witness.has_operations());
        assert_eq!(witness.operation_count(), 0);
    }

    #[test]
    fn test_witness_operation_count() {
        let mut witness = StepWitness::new();
        witness.record_read(0x1000, 0x42);
        witness.record_read(0x1001, 0x43);
        witness.record_write(0x2000, 0xFF);
        witness.record_display(DisplayOp::Clear { color: 0 });

        assert_eq!(witness.operation_count(), 4);
    }

    // ========================================================================
    // Trace tests
    // ========================================================================

    #[test]
    fn test_trace_new() {
        let state = Worms8State::default();
        let trace = Trace::new(12345, [0u8; 32], state);

        assert_eq!(trace.seed, 12345);
        assert_eq!(trace.step_count(), 0);
    }

    #[test]
    fn test_trace_add_step() {
        let state = Worms8State::default();
        let mut trace = Trace::new(12345, [0u8; 32], state.clone());

        let mut witness = StepWitness::with_state(0, state.clone());
        witness.state_before.pc = 0x200;
        witness.record_read(0x200, 0x12);

        trace.add_step_only(witness);

        assert_eq!(trace.step_count(), 1);
    }

    #[test]
    fn test_trace_total_ops() {
        let state = Worms8State::default();
        let mut trace = Trace::new(12345, [0u8; 32], state.clone());

        let mut w1 = StepWitness::new();
        w1.record_read(0x200, 0x12);
        w1.record_read(0x201, 0x34);

        let mut w2 = StepWitness::new();
        w2.record_write(0x300, 0xFF);
        w2.record_display(DisplayOp::Clear { color: 0 });

        trace.add_step_only(w1);
        trace.add_step_only(w2);

        assert_eq!(trace.total_mem_ops(), 3);
        assert_eq!(trace.total_display_ops(), 1);
    }

    #[test]
    fn test_trace_finalize() {
        let state = Worms8State::default();
        let mut trace = Trace::new(12345, [0u8; 32], state.clone());

        let mut final_state = state;
        final_state.pc = 0x500;

        trace.finalize(final_state, 1000, Some(0));

        assert_eq!(trace.final_state.pc, 0x500);
        assert_eq!(trace.total_frames, 1000);
        assert_eq!(trace.winner, Some(0));
    }

    #[test]
    fn test_trace_compute_hash() {
        let state = Worms8State::default();
        let trace1 = Trace::new(12345, [0u8; 32], state.clone());
        let trace2 = Trace::new(12345, [0u8; 32], state.clone());
        let trace3 = Trace::new(99999, [0u8; 32], state);

        let hash1 = trace1.compute_hash();
        let hash2 = trace2.compute_hash();
        let hash3 = trace3.compute_hash();

        // Same parameters = same hash
        assert_eq!(hash1, hash2);
        // Different seed = different hash
        assert_ne!(hash1, hash3);
    }

    #[test]
    fn test_trace_serialization() {
        let state = Worms8State::default();
        let mut trace = Trace::new(12345, [1u8; 32], state);
        trace.total_frames = 5000;
        trace.winner = Some(1);

        let bytes = trace.to_bytes();

        // Check magic
        assert_eq!(&bytes[0..8], b"WORMS8TR");

        // Parse header
        let (seed, rom_hash, _step_count) = Trace::from_bytes_header(&bytes).unwrap();
        assert_eq!(seed, 12345);
        assert_eq!(rom_hash, [1u8; 32]);
    }

    #[test]
    fn test_trace_invalid_magic() {
        let bytes = b"INVALID!0000000000000000000000000000000000000000000000";
        let result = Trace::from_bytes_header(bytes);
        assert!(result.is_err());
    }

    // ========================================================================
    // TraceStats tests
    // ========================================================================

    #[test]
    fn test_stats_from_trace() {
        let state = Worms8State::default();
        let mut trace = Trace::new(12345, [0u8; 32], state.clone());

        let mut w1 = StepWitness::new();
        w1.record_read(0x200, 0x12);
        w1.record_read(0x200, 0x12); // Same address
        w1.record_write(0x300, 0xFF);

        let mut w2 = StepWitness::new();
        w2.record_display(DisplayOp::Clear { color: 0 });
        w2.record_terrain(TerrainOp::Explode { cx: 0, cy: 0, radius: 10, pixels_destroyed: 100 });

        trace.add_step_only(w1);
        trace.add_step_only(w2);

        let stats = TraceStats::from_trace(&trace);

        assert_eq!(stats.steps, 2);
        assert_eq!(stats.mem_reads, 2);
        assert_eq!(stats.mem_writes, 1);
        assert_eq!(stats.display_ops, 1);
        assert_eq!(stats.terrain_ops, 1);
        assert_eq!(stats.unique_addresses, 2); // 0x200 and 0x300
    }
}
