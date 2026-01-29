//! Proof generation for CHIP-8 execution.
//!
//! This module implements the full STARK proving pipeline using STWO:
//! 1. Generate traces from execution
//! 2. Convert to CircleEvaluation format
//! 3. Setup commitment scheme
//! 4. Commit traces
//! 5. Generate interaction traces (LogUp)
//! 6. Generate STARK proof

use stwo::core::channel::{Blake2sChannel, Channel as ChannelTrait};
use stwo::core::fields::m31::BaseField;
use stwo::core::poly::circle::CanonicCoset;
use stwo::core::proof_of_work::GrindOps;
use stwo::core::vcs::blake2_merkle::Blake2sMerkleChannel;
use stwo::prover::backend::simd::SimdBackend;
use stwo::prover::poly::circle::PolyOps;
use stwo::prover::{prove, CommitmentSchemeProver};

use crate::trace::Trace;

use super::components::Components;
use super::interaction::generate_interaction_trace;
use super::relations::LookupElements;
use super::trace_gen::{create_claim, generate_traces};
use super::types::{
    default_pcs_config, Chip8Proof, Claim, InteractionClaim, M31, POW_BITS, ProverError, QM31,
};

/// Generate a proof of CHIP-8 execution.
///
/// # Arguments
/// * `trace` - Execution trace from the VM
/// * `rom` - The ROM bytes that were executed
///
/// # Returns
/// A `Chip8Proof` containing the STARK proof and public data.
pub fn prove_execution(trace: &Trace, rom: &[u8]) -> Result<Chip8Proof, ProverError> {
    // Step 1: Generate raw traces (columnar format)
    let (raw_traces, public_data) = generate_traces(trace, rom)?;

    // Step 2: Create claim (trace sizes)
    let claim = create_claim(&raw_traces);

    // Step 3: Get config and compute max log size
    let config = default_pcs_config();
    let log_size = claim
        .cpu_log_size
        .max(claim.memory_log_size)
        .max(claim.display_log_size);

    // Step 4: Precompute twiddles for FFT
    let twiddles = SimdBackend::precompute_twiddles(
        CanonicCoset::new(log_size + 2 + config.fri_config.log_blowup_factor)
            .circle_domain()
            .half_coset,
    );

    // Step 5: Setup Fiat-Shamir channel and commitment scheme
    let channel = &mut Blake2sChannel::default();
    let mut commitment_scheme =
        CommitmentSchemeProver::<_, Blake2sMerkleChannel>::new(config, &twiddles);

    // Enable storing polynomial coefficients for domain evaluation
    commitment_scheme.set_store_polynomials_coefficients();

    // Step 6: Mix public data into channel
    public_data.mix_into(channel);

    // Step 7: Convert raw traces to CircleEvaluations and commit
    let cpu_evals = raw_traces_to_circle_evals(&raw_traces.cpu, claim.cpu_log_size);

    // Tree 0: Preprocessed columns (empty for now)
    let tree0_builder = commitment_scheme.tree_builder();
    tree0_builder.commit(channel);

    // Tree 1: CPU trace columns
    let mut tree1_builder = commitment_scheme.tree_builder();
    tree1_builder.extend_evals(cpu_evals);
    tree1_builder.commit(channel);

    // NOTE: Memory and display traces are generated but not committed separately yet.
    // They are used for LogUp sum computation but the actual trace commitment
    // will be added when Memory/Display components properly integrate with
    // the tree location allocation system.
    // For now, memory/display consistency is computed via interaction traces
    // but not cryptographically enforced via separate tree commitments.

    // Step 8: Mix claim into channel
    claim.mix_into(channel);

    // Step 9: Proof of work
    let pow_nonce = SimdBackend::grind(channel, POW_BITS);
    channel.mix_u64(pow_nonce);

    // Step 10: Draw lookup elements from channel
    let lookup_elements = draw_lookup_elements_from_channel(channel);

    // Step 11: Generate interaction traces (LogUp)
    let (interaction_evals, claimed_sum) = generate_interaction_trace(
        &raw_traces,
        &lookup_elements.memory,
        &lookup_elements.display,
    );

    // Compute interaction claim with actual LogUp sum
    // Split the sum into memory and display components (for now, put all in memory)
    let interaction_claim = InteractionClaim::new(
        claimed_sum.into(), // memory_sum
        QM31::from_u32_unchecked(0, 0, 0, 0), // display_sum (included in memory_sum for now)
        vec![claim.memory_log_size, claim.display_log_size], // interaction trace sizes
    );
    interaction_claim.mix_into(channel);

    // Interaction traces are generated for LogUp sum computation
    // but not committed as a separate tree yet.
    // Full LogUp commitment will be added when components properly integrate.
    let _ = interaction_evals;

    // Step 12: Create components with matching trace structure
    let components = Components::new(&claim, &lookup_elements, &interaction_claim);

    // Step 13: Generate STARK proof
    let stark_proof = prove(&components.provers(), channel, commitment_scheme)
        .map_err(|e| ProverError::ProofGeneration(format!("{:?}", e)))?;

    // Step 14: Serialize the STARK proof
    let stark_proof_bytes = serialize_stark_proof(&stark_proof, &claim);

    Ok(Chip8Proof {
        public_data,
        claim,
        interaction_claim,
        stark_proof_bytes,
        pow_nonce,
    })
}

/// Convert raw trace columns (Vec<Vec<M31>>) to CircleEvaluations.
fn raw_traces_to_circle_evals(
    columns: &[Vec<M31>],
    log_size: u32,
) -> Vec<stwo::prover::poly::circle::CircleEvaluation<SimdBackend, BaseField, stwo::prover::poly::BitReversedOrder>> {
    use stwo::prover::backend::simd::column::BaseColumn;
    use stwo::prover::poly::circle::CircleEvaluation;
    use stwo::prover::poly::BitReversedOrder;

    let domain = CanonicCoset::new(log_size).circle_domain();

    columns
        .iter()
        .map(|col| {
            // Convert Vec<M31> to BaseColumn
            let values: Vec<BaseField> = col.iter().map(|&m| m).collect();
            let base_col = BaseColumn::from_iter(values);
            CircleEvaluation::<SimdBackend, BaseField, BitReversedOrder>::new(domain, base_col)
        })
        .collect()
}

/// Draw lookup elements from the Fiat-Shamir channel.
fn draw_lookup_elements_from_channel(channel: &mut Blake2sChannel) -> LookupElements {
    // Draw random QM31 elements for LogUp relations
    let mut memory = [QM31::from_u32_unchecked(0, 0, 0, 0); 5];
    let mut display = [QM31::from_u32_unchecked(0, 0, 0, 0); 5];

    for i in 0..5 {
        memory[i] = channel.draw_secure_felt();
        display[i] = channel.draw_secure_felt();
    }

    LookupElements::from_raw(memory, display)
}

/// Serialize the STARK proof to bytes.
fn serialize_stark_proof(
    proof: &stwo::core::proof::StarkProof<stwo::core::vcs::blake2_merkle::Blake2sMerkleHasher>,
    claim: &Claim,
) -> Vec<u8> {
    let mut bytes = Vec::new();

    // Magic bytes
    bytes.extend_from_slice(b"CHIP8ZK");

    // Version 3 = full serialized STARK proof
    bytes.push(3);

    // Claim sizes
    bytes.extend_from_slice(&claim.cpu_log_size.to_le_bytes());
    bytes.extend_from_slice(&claim.memory_log_size.to_le_bytes());
    bytes.extend_from_slice(&claim.display_log_size.to_le_bytes());

    // Serialize actual STARK proof using bincode
    let proof_bytes = bincode::serialize(proof).expect("STARK proof serialization failed");
    bytes.extend_from_slice(&(proof_bytes.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&proof_bytes);

    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chip8::{Chip8, Chip8Config};
    use crate::trace::Trace;

    #[test]
    fn test_prove_simple_execution() {
        // Simple ROM: LD V0, 5; JP 0x200
        let rom = vec![0x60, 0x05, 0x12, 0x00];

        let cfg = Chip8Config::default();
        let mut vm = Chip8::with_seed(cfg, 12345);
        vm.load_rom(&rom);

        let trace = Trace::generate(&mut vm, 10, 12345).unwrap();
        let proof = prove_execution(&trace, &rom);

        assert!(proof.is_ok());
        let proof = proof.unwrap();
        assert_eq!(proof.public_data.initial_pc, 0x200);
        assert!(proof.public_data.num_steps <= 10);
        assert!(!proof.stark_proof_bytes.is_empty());
    }
}
