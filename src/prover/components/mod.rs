//! AIR components for CHIP-8 proving.
//!
//! Each component implements constraints for a part of the execution:
//! - CPU: Instruction decode and execution constraints
//! - Memory: Memory access consistency via LogUp
//! - Display: Pixel operation constraints

pub mod cpu;
pub mod display;
pub mod memory;

use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::ComponentProver;

use super::relations::LookupElements;
use super::types::Claim;

/// All AIR components bundled together.
pub struct Components {
    /// Legacy constraint wrappers for compatibility
    pub cpu: cpu::CpuConstraints,
    pub memory: memory::MemoryConstraints,
    pub display: display::DisplayConstraints,

    /// Actual component for proving
    cpu_component: cpu::CpuComponent,
}

impl Components {
    /// Create all components from claim and lookup elements.
    pub fn new(claim: &Claim, lookup_elements: &LookupElements) -> Self {
        // Create legacy constraint structs for compatibility
        let cpu = cpu::CpuConstraints::new(claim.cpu_log_size, lookup_elements.clone());
        let memory = memory::MemoryConstraints::new(claim.memory_log_size, lookup_elements.clone());
        let display = display::DisplayConstraints::new(claim.display_log_size, lookup_elements.clone());

        // Create the actual component for proving
        let cpu_component = cpu::CpuComponent::new(claim.cpu_log_size, lookup_elements.clone());

        Self {
            cpu,
            memory,
            display,
            cpu_component,
        }
    }

    /// Get all component provers for STARK proving.
    pub fn provers(&self) -> Vec<&dyn ComponentProver<SimdBackend>> {
        vec![&self.cpu_component]
    }

    /// Get all component verifiers.
    pub fn verifiers(&self) -> Vec<&dyn stwo::core::air::Component> {
        vec![&self.cpu_component]
    }
}
