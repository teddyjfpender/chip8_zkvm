//! AIR components for CHIP-8 proving.
//!
//! Each component implements constraints for a part of the execution:
//! - CPU: Instruction decode and execution constraints
//! - Memory: Memory access consistency via LogUp
//! - Display: Pixel operation constraints
//!
//! Note: Full AIR constraint implementation requires STWO with the `prover` feature,
//! which needs nightly Rust. These modules define the constraint logic that would
//! be used with STWO's FrameworkEval trait.

pub mod cpu;
pub mod memory;
pub mod display;

use super::relations::LookupElements;
use super::types::Claim;

/// All AIR components bundled together.
pub struct Components {
    pub cpu: cpu::CpuConstraints,
    pub memory: memory::MemoryConstraints,
    pub display: display::DisplayConstraints,
}

impl Components {
    /// Create all components from claim and lookup elements.
    pub fn new(claim: &Claim, lookup_elements: &LookupElements) -> Self {
        Self {
            cpu: cpu::CpuConstraints::new(claim.cpu_log_size, lookup_elements.clone()),
            memory: memory::MemoryConstraints::new(claim.memory_log_size, lookup_elements.clone()),
            display: display::DisplayConstraints::new(claim.display_log_size, lookup_elements.clone()),
        }
    }
}
