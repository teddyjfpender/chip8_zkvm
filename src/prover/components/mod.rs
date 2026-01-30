//! AIR components for CHIP-8 proving.
//!
//! Following the stark-v pattern, this module provides:
//! - FrameworkEval implementations for CPU, Memory, Display
//! - A shared TraceLocationAllocator for column position tracking
//! - Multi-component proving with all constraints verified

pub mod cpu;
pub mod display;
pub mod memory;
pub mod unified;

use stwo::core::fields::qm31::SecureField;
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::ComponentProver;
use stwo_constraint_framework::{FrameworkComponent, TraceLocationAllocator};

use super::relations::LookupElements;
use super::types::{Claim, InteractionClaim};

/// All AIR components bundled together.
/// Following stark-v pattern: uses FrameworkComponent with shared TraceLocationAllocator.
pub struct Components {
    /// CPU component using FrameworkEval (42 constraints)
    cpu_framework: FrameworkComponent<unified::CpuEval>,
    /// Memory component using FrameworkEval (3 constraints)
    memory_framework: FrameworkComponent<unified::MemoryEval>,
    /// Display component using FrameworkEval (5 constraints)
    display_framework: FrameworkComponent<unified::DisplayEval>,

    /// Legacy constraint wrappers for compatibility
    #[allow(dead_code)]
    pub cpu: cpu::CpuConstraints,
    #[allow(dead_code)]
    pub memory_constraints: memory::MemoryConstraints,
    #[allow(dead_code)]
    pub display_constraints: display::DisplayConstraints,
}

impl Components {
    /// Create all components from claim, lookup elements, and interaction claim.
    ///
    /// Following stark-v pattern:
    /// 1. Create a single TraceLocationAllocator
    /// 2. Create each FrameworkComponent in order (CPU, Memory, Display)
    /// 3. The allocator tracks column positions across all components
    pub fn new(
        claim: &Claim,
        lookup_elements: &LookupElements,
        interaction_claim: &InteractionClaim,
    ) -> Self {
        // Create a single TraceLocationAllocator shared across all components
        // This tracks column positions: CPU(0-71), Memory(72-79), Display(80-86)
        let mut allocator = TraceLocationAllocator::default();

        // CPU component: 72 columns, 42 constraints
        let cpu_eval = unified::CpuEval::new(claim.cpu_log_size, lookup_elements.clone());
        let cpu_framework = FrameworkComponent::new(
            &mut allocator,
            cpu_eval,
            SecureField::from(interaction_claim.memory_sum_qm31()), // CPU's claimed sum
        );

        // Memory component: 8 columns, 3 constraints
        let memory_eval = unified::MemoryEval::new(claim.memory_log_size, lookup_elements.clone());
        let memory_framework = FrameworkComponent::new(
            &mut allocator,
            memory_eval,
            SecureField::from(interaction_claim.memory_sum_qm31()),
        );

        // Display component: 7 columns, 5 constraints
        let display_eval = unified::DisplayEval::new(claim.display_log_size, lookup_elements.clone());
        let display_framework = FrameworkComponent::new(
            &mut allocator,
            display_eval,
            SecureField::from(interaction_claim.display_sum_qm31()),
        );

        // Legacy wrappers (kept for potential debugging)
        let cpu = cpu::CpuConstraints::new(claim.cpu_log_size, lookup_elements.clone());
        let memory_constraints =
            memory::MemoryConstraints::new(claim.memory_log_size, lookup_elements.clone());
        let display_constraints =
            display::DisplayConstraints::new(claim.display_log_size, lookup_elements.clone());

        Self {
            cpu_framework,
            memory_framework,
            display_framework,
            cpu,
            memory_constraints,
            display_constraints,
        }
    }

    /// Get all component provers for STARK proving.
    ///
    /// Returns all three FrameworkComponents (CPU, Memory, Display).
    /// Tree structure:
    /// - Tree 0: Preprocessed (empty)
    /// - Tree 1: Main trace (CPU:72 + Memory:8 + Display:7 = 87 columns)
    /// - Tree 2: Interaction trace (LogUp columns)
    pub fn provers(&self) -> Vec<&dyn ComponentProver<SimdBackend>> {
        vec![
            &self.cpu_framework,
            &self.memory_framework,
            &self.display_framework,
        ]
    }

    /// Get CPU-only provers for debugging.
    pub fn cpu_only_provers(&self) -> Vec<&dyn ComponentProver<SimdBackend>> {
        vec![&self.cpu_framework]
    }

    /// Get all component verifiers.
    pub fn verifiers(&self) -> Vec<&dyn stwo::core::air::Component> {
        vec![
            &self.cpu_framework,
            &self.memory_framework,
            &self.display_framework,
        ]
    }

    /// Get CPU-only verifiers for debugging.
    pub fn cpu_only_verifiers(&self) -> Vec<&dyn stwo::core::air::Component> {
        vec![&self.cpu_framework]
    }
}
