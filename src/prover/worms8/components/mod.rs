//! AIR components for WORMS-8 proving.
//!
//! Following the stark-v pattern, this module provides:
//! - FrameworkEval implementations for CPU, Memory, Display, Terrain
//! - A shared TraceLocationAllocator for column position tracking
//! - Multi-component proving with all constraints verified

pub mod unified;

use stwo::core::fields::qm31::SecureField;
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::ComponentProver;
use stwo_constraint_framework::{FrameworkComponent, TraceLocationAllocator};

use super::relations::Worms8LookupElements;
use super::types::{Worms8Claim, Worms8InteractionClaim};

/// All WORMS-8 AIR components bundled together.
/// Following stark-v pattern: uses FrameworkComponent with shared TraceLocationAllocator.
pub struct Worms8Components {
    /// CPU component using FrameworkEval
    cpu_framework: FrameworkComponent<unified::Worms8CpuEval>,
    /// Memory component using FrameworkEval
    memory_framework: FrameworkComponent<unified::Worms8MemoryEval>,
    /// Display component using FrameworkEval
    display_framework: FrameworkComponent<unified::Worms8DisplayEval>,
    /// Terrain component using FrameworkEval
    terrain_framework: FrameworkComponent<unified::Worms8TerrainEval>,
}

impl Worms8Components {
    /// Create all components from claim, lookup elements, and interaction claim.
    ///
    /// Following stark-v pattern:
    /// 1. Create a single TraceLocationAllocator
    /// 2. Create each FrameworkComponent in order (CPU, Memory, Display, Terrain)
    /// 3. The allocator tracks column positions across all components
    pub fn new(
        claim: &Worms8Claim,
        lookup_elements: &Worms8LookupElements,
        interaction_claim: &Worms8InteractionClaim,
    ) -> Self {
        // Create a single TraceLocationAllocator shared across all components
        let mut allocator = TraceLocationAllocator::default();

        // CPU component: 112 columns
        let cpu_eval = unified::Worms8CpuEval::new(claim.cpu_log_size, lookup_elements.clone());
        let cpu_framework = FrameworkComponent::new(
            &mut allocator,
            cpu_eval,
            SecureField::from(interaction_claim.memory_sum_qm31()),
        );

        // Memory component: 9 columns
        let memory_eval =
            unified::Worms8MemoryEval::new(claim.memory_log_size, lookup_elements.clone());
        let memory_framework = FrameworkComponent::new(
            &mut allocator,
            memory_eval,
            SecureField::from(interaction_claim.memory_sum_qm31()),
        );

        // Display component: 7 columns
        let display_eval =
            unified::Worms8DisplayEval::new(claim.display_log_size, lookup_elements.clone());
        let display_framework = FrameworkComponent::new(
            &mut allocator,
            display_eval,
            SecureField::from(interaction_claim.display_sum_qm31()),
        );

        // Terrain component: 9 columns
        let terrain_eval =
            unified::Worms8TerrainEval::new(claim.terrain_log_size, lookup_elements.clone());
        let terrain_framework = FrameworkComponent::new(
            &mut allocator,
            terrain_eval,
            SecureField::from(interaction_claim.terrain_sum_qm31()),
        );

        Self {
            cpu_framework,
            memory_framework,
            display_framework,
            terrain_framework,
        }
    }

    /// Get all component provers for STARK proving.
    ///
    /// Returns all four FrameworkComponents (CPU, Memory, Display, Terrain).
    /// Tree structure:
    /// - Tree 0: Preprocessed (empty)
    /// - Tree 1: Main trace (CPU:112 + Memory:9 + Display:7 + Terrain:9 = 137 columns)
    /// - Tree 2: Interaction trace (LogUp columns)
    pub fn provers(&self) -> Vec<&dyn ComponentProver<SimdBackend>> {
        vec![
            &self.cpu_framework,
            &self.memory_framework,
            &self.display_framework,
            &self.terrain_framework,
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
            &self.terrain_framework,
        ]
    }

    /// Get CPU-only verifiers for debugging.
    pub fn cpu_only_verifiers(&self) -> Vec<&dyn stwo::core::air::Component> {
        vec![&self.cpu_framework]
    }
}
