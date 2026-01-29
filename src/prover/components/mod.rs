//! AIR components for CHIP-8 proving.
//!
//! Each component implements constraints for a part of the execution:
//! - CPU: Instruction decode and execution constraints
//! - Memory: Memory access consistency via LogUp
//! - Display: Pixel operation constraints
//! - Unified: Combined component using FrameworkEval for LogUp coordination

pub mod cpu;
pub mod display;
pub mod memory;
pub mod unified;

use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::ComponentProver;
use stwo_constraint_framework::{FrameworkComponent, TraceLocationAllocator};

use super::relations::LookupElements;
use super::types::{Claim, InteractionClaim};

/// All AIR components bundled together.
pub struct Components {
    /// Legacy constraint wrappers for compatibility
    pub cpu: cpu::CpuConstraints,
    pub memory_constraints: memory::MemoryConstraints,
    pub display_constraints: display::DisplayConstraints,

    /// Unified component using FrameworkComponent
    unified_component: FrameworkComponent<unified::Chip8Eval>,

    /// Manual CPU component (kept for reference)
    #[allow(dead_code)]
    cpu_component: cpu::CpuComponent,
    #[allow(dead_code)]
    memory_component: memory::MemoryComponent,
    #[allow(dead_code)]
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

        // Create unified component using FrameworkComponent with TraceLocationAllocator
        let mut allocator = TraceLocationAllocator::default();
        let chip8_eval = unified::Chip8Eval::new(claim.cpu_log_size, lookup_elements.clone());
        let unified_component = FrameworkComponent::new(
            &mut allocator,
            chip8_eval,
            interaction_claim.total_sum().into(), // Claimed LogUp sum
        );

        // Keep manual components for reference/testing
        let cpu_component = cpu::CpuComponent::new(claim.cpu_log_size, lookup_elements.clone());
        let memory_component = memory::MemoryComponent::new(
            claim.memory_log_size,
            lookup_elements.clone(),
            interaction_claim.memory_sum_qm31().into(),
        );
        let display_component = display::DisplayComponent::new(
            claim.display_log_size,
            lookup_elements.clone(),
            interaction_claim.display_sum_qm31().into(),
        );

        Self {
            cpu,
            memory_constraints,
            display_constraints,
            unified_component,
            cpu_component,
            memory_component,
            display_component,
        }
    }

    /// Get all component provers for STARK proving.
    ///
    /// NOTE: Using manual CpuComponent for now since the unified FrameworkComponent
    /// requires coordinating tree allocation with the commitment scheme.
    /// The unified component is available for future integration when full
    /// tree coordination is implemented.
    pub fn provers(&self) -> Vec<&dyn ComponentProver<SimdBackend>> {
        // Use manual CPU component (tree structure matches our commits)
        vec![&self.cpu_component]
    }

    /// Get all component verifiers.
    pub fn verifiers(&self) -> Vec<&dyn stwo::core::air::Component> {
        vec![&self.cpu_component]
    }

    /// Get unified component (for future full LogUp integration).
    #[allow(dead_code)]
    pub fn unified_component(&self) -> &FrameworkComponent<unified::Chip8Eval> {
        &self.unified_component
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
