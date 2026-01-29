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
use super::types::{Claim, InteractionClaim};

/// All AIR components bundled together.
pub struct Components {
    /// Legacy constraint wrappers for compatibility
    pub cpu: cpu::CpuConstraints,
    pub memory_constraints: memory::MemoryConstraints,
    pub display_constraints: display::DisplayConstraints,

    /// Actual components for proving
    cpu_component: cpu::CpuComponent,
    memory_component: memory::MemoryComponent,
    display_component: display::DisplayComponent,
}

impl Components {
    /// Create all components from claim, lookup elements, and interaction claim.
    pub fn new(
        claim: &Claim,
        lookup_elements: &LookupElements,
        interaction_claim: &InteractionClaim,
    ) -> Self {
        // Create legacy constraint structs for compatibility
        let cpu = cpu::CpuConstraints::new(claim.cpu_log_size, lookup_elements.clone());
        let memory_constraints =
            memory::MemoryConstraints::new(claim.memory_log_size, lookup_elements.clone());
        let display_constraints =
            display::DisplayConstraints::new(claim.display_log_size, lookup_elements.clone());

        // Create actual components for proving
        let cpu_component = cpu::CpuComponent::new(claim.cpu_log_size, lookup_elements.clone());

        // Memory component with claimed sum from interaction trace
        let memory_component = memory::MemoryComponent::new(
            claim.memory_log_size,
            lookup_elements.clone(),
            interaction_claim.memory_sum_qm31().into(),
        );

        // Display component with claimed sum
        let display_component = display::DisplayComponent::new(
            claim.display_log_size,
            lookup_elements.clone(),
            interaction_claim.display_sum_qm31().into(),
        );

        Self {
            cpu,
            memory_constraints,
            display_constraints,
            cpu_component,
            memory_component,
            display_component,
        }
    }

    /// Get all component provers for STARK proving.
    ///
    /// NOTE: Currently only CPU component is included because Memory and Display
    /// components need proper tree location coordination. The Memory and Display
    /// traces are committed for future constraint verification, but their
    /// components don't participate in the proof yet.
    pub fn provers(&self) -> Vec<&dyn ComponentProver<SimdBackend>> {
        // For now, only include CPU component
        // Memory and Display components will be added when tree structure is unified
        vec![&self.cpu_component]
    }

    /// Get all component verifiers.
    pub fn verifiers(&self) -> Vec<&dyn stwo::core::air::Component> {
        // For now, only include CPU component
        vec![&self.cpu_component]
    }

    /// Get the memory component for future use.
    #[allow(dead_code)]
    pub fn memory_component(&self) -> &memory::MemoryComponent {
        &self.memory_component
    }

    /// Get the display component for future use.
    #[allow(dead_code)]
    pub fn display_component(&self) -> &display::DisplayComponent {
        &self.display_component
    }
}
