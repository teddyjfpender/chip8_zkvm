//! Proof generation for WORMS-8 execution.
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

use crate::worms8::trace::Trace as Worms8Trace;

use super::components::Worms8Components;
use super::interaction::generate_interaction_trace;
use super::relations::Worms8LookupElements;
use super::trace_gen::{create_claim, generate_traces};
use super::types::{
    default_pcs_config, Worms8Claim, Worms8InteractionClaim, Worms8Proof, Worms8ProverError, M31,
    POW_BITS,
};

/// Generate a proof of WORMS-8 execution.
///
/// # Arguments
/// * `trace` - Execution trace from the WORMS-8 VM
/// * `rom` - The ROM bytes that were executed
///
/// # Returns
/// A `Worms8Proof` containing the STARK proof and public data.
pub fn prove_execution(trace: &Worms8Trace, rom: &[u8]) -> Result<Worms8Proof, Worms8ProverError> {
    // Step 1: Generate raw traces (columnar format)
    let (raw_traces, public_data) = generate_traces(trace, rom)?;

    // Step 2: Create claim (trace sizes)
    let claim = create_claim(&raw_traces);

    // Step 3: Get config and compute max log size
    let config = default_pcs_config();
    let log_size = claim
        .cpu_log_size
        .max(claim.memory_log_size)
        .max(claim.display_log_size)
        .max(claim.terrain_log_size);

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
    commitment_scheme.set_store_polynomials_coefficients();

    // Step 6: Mix public data into channel
    public_data.mix_into(channel);

    // Step 7: Convert raw traces to CircleEvaluations and commit
    let cpu_evals = raw_traces_to_circle_evals(&raw_traces.cpu, claim.cpu_log_size);
    let memory_evals = raw_traces_to_circle_evals(&raw_traces.memory, claim.memory_log_size);
    let display_evals = raw_traces_to_circle_evals(&raw_traces.display, claim.display_log_size);
    let terrain_evals = raw_traces_to_circle_evals(&raw_traces.terrain, claim.terrain_log_size);

    // Tree 0: Preprocessed columns (empty)
    let tree0_builder = commitment_scheme.tree_builder();
    tree0_builder.commit(channel);

    // Tree 1: ALL main trace columns
    let mut tree1_builder = commitment_scheme.tree_builder();
    tree1_builder.extend_evals(cpu_evals);
    tree1_builder.extend_evals(memory_evals);
    tree1_builder.extend_evals(display_evals);
    tree1_builder.extend_evals(terrain_evals);
    tree1_builder.commit(channel);

    // Step 8: Mix claim into channel
    claim.mix_into(channel);

    // Step 9: Proof of work
    let pow_nonce = SimdBackend::grind(channel, POW_BITS);
    channel.mix_u64(pow_nonce);

    // Step 10: Draw lookup elements from channel
    let lookup_elements = Worms8LookupElements::draw(channel);

    // Step 11: Generate interaction traces (LogUp)
    let interaction_result = generate_interaction_trace(&raw_traces, &lookup_elements);

    // Compute interaction claim
    let interaction_claim = Worms8InteractionClaim::new(
        interaction_result.memory_sum.into(),
        interaction_result.display_sum.into(),
        interaction_result.terrain_sum.into(),
        interaction_result.cpu_sum.into(),
        interaction_result.log_sizes.clone(),
    );
    interaction_claim.mix_into(channel);

    // Tree 2: Interaction trace (LogUp columns)
    if !interaction_result.columns.is_empty() {
        let mut tree2_builder = commitment_scheme.tree_builder();
        tree2_builder.extend_evals(interaction_result.columns);
        tree2_builder.commit(channel);
    }

    // Step 12: Create components with matching trace structure
    let components = Worms8Components::new(&claim, &lookup_elements, &interaction_claim);

    // Step 13: Generate STARK proof
    let stark_proof = prove(&components.provers(), channel, commitment_scheme)
        .map_err(|e| Worms8ProverError::ProofGeneration(format!("{:?}", e)))?;

    // Step 14: Serialize the STARK proof
    let stark_proof_bytes = serialize_stark_proof(&stark_proof, &claim);

    Ok(Worms8Proof {
        public_data,
        claim,
        interaction_claim,
        stark_proof_bytes,
        pow_nonce,
    })
}

/// Convert raw trace columns to CircleEvaluations.
fn raw_traces_to_circle_evals(
    columns: &[Vec<M31>],
    log_size: u32,
) -> Vec<
    stwo::prover::poly::circle::CircleEvaluation<
        SimdBackend,
        BaseField,
        stwo::prover::poly::BitReversedOrder,
    >,
> {
    use stwo::prover::backend::simd::column::BaseColumn;
    use stwo::prover::poly::circle::CircleEvaluation;
    use stwo::prover::poly::BitReversedOrder;

    let domain = CanonicCoset::new(log_size).circle_domain();

    columns
        .iter()
        .map(|col| {
            let values: Vec<BaseField> = col.iter().copied().collect();
            let base_col = BaseColumn::from_iter(values);
            CircleEvaluation::<SimdBackend, BaseField, BitReversedOrder>::new(domain, base_col)
        })
        .collect()
}

/// Serialize the STARK proof to bytes.
fn serialize_stark_proof(
    proof: &stwo::core::proof::StarkProof<stwo::core::vcs::blake2_merkle::Blake2sMerkleHasher>,
    claim: &Worms8Claim,
) -> Vec<u8> {
    let mut bytes = Vec::new();

    // Magic bytes
    bytes.extend_from_slice(b"WORMS8ZK");

    // Version 1 = full serialized STARK proof
    bytes.push(1);

    // Claim sizes
    bytes.extend_from_slice(&claim.cpu_log_size.to_le_bytes());
    bytes.extend_from_slice(&claim.memory_log_size.to_le_bytes());
    bytes.extend_from_slice(&claim.display_log_size.to_le_bytes());
    bytes.extend_from_slice(&claim.terrain_log_size.to_le_bytes());

    // Serialize actual STARK proof using bincode
    let proof_bytes = bincode::serialize(proof).expect("STARK proof serialization failed");
    bytes.extend_from_slice(&(proof_bytes.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&proof_bytes);

    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worms8::trace::{StepWitness, Trace as Worms8Trace};
    use crate::worms8::vm::Worms8;

    /// Generate a trace from WORMS-8 VM execution.
    fn generate_trace(vm: &mut Worms8, rom: &[u8], max_steps: usize) -> Worms8Trace {
        use blake2::{Blake2s256, Digest};

        // Compute ROM hash
        let mut hasher = Blake2s256::new();
        hasher.update(rom);
        let rom_hash: [u8; 32] = hasher.finalize().into();

        let initial_state = vm.state.clone();
        let mut trace = Worms8Trace::new(12345, rom_hash, initial_state);

        for step_num in 0..max_steps {
            let state_before = vm.state.clone();

            // Fetch opcode
            let pc = vm.state.pc;
            let hi = vm.mem.read_u8(pc);
            let lo = vm.mem.read_u8(pc + 1);
            let opcode = ((hi as u16) << 8) | (lo as u16);

            // Check for halt
            if opcode == 0x0000 {
                break;
            }

            // Create witness
            let mut witness = StepWitness::with_state(step_num as u64, state_before);
            witness.opcode = opcode;

            // Execute step
            let outcome = vm.step(false);
            if outcome.is_err() {
                break;
            }

            let state_after = vm.state.clone();
            trace.add_step(witness, state_after);

            // Check for halt/wait
            match outcome.unwrap() {
                crate::worms8::vm::StepOutcome::Halt => break,
                crate::worms8::vm::StepOutcome::WaitForKey => break,
                crate::worms8::vm::StepOutcome::Continue => {}
            }
        }

        trace.finalize(vm.state.clone(), trace.steps.len() as u64, None);
        trace
    }

    #[test]
    fn test_prove_simple_execution() {
        // Simple ROM: LD V0, 5; JP 0x200 (infinite loop)
        // 0x6005 = LD V0, 0x05
        // 0x1200 = JP 0x200
        let rom = vec![0x60, 0x05, 0x12, 0x00];

        let mut vm = Worms8::with_seed(12345);
        vm.load_rom(&rom);

        let trace = generate_trace(&mut vm, &rom, 10);
        assert!(!trace.steps.is_empty(), "Trace should have steps");

        let proof = prove_execution(&trace, &rom);
        assert!(proof.is_ok(), "Proof failed: {:?}", proof.err());

        let proof = proof.unwrap();
        assert_eq!(proof.public_data.initial_pc, 0x200);
        assert!(proof.public_data.num_steps <= 10);
        assert!(!proof.stark_proof_bytes.is_empty());

        // Verify magic bytes
        assert_eq!(&proof.stark_proof_bytes[0..8], b"WORMS8ZK");
    }

    #[test]
    fn test_prove_arithmetic_ops() {
        // ROM with arithmetic operations:
        // 0x6005 = LD V0, 5
        // 0x6103 = LD V1, 3
        // 0x8014 = ADD V0, V1 (V0 = V0 + V1 = 8)
        // 0x1200 = JP 0x200
        let rom = vec![
            0x60, 0x05, // LD V0, 5
            0x61, 0x03, // LD V1, 3
            0x80, 0x14, // ADD V0, V1
            0x12, 0x00, // JP 0x200
        ];

        let mut vm = Worms8::with_seed(42);
        vm.load_rom(&rom);

        let trace = generate_trace(&mut vm, &rom, 20);
        assert!(trace.steps.len() >= 3, "Should have at least 3 steps");

        let proof = prove_execution(&trace, &rom);
        assert!(proof.is_ok(), "Proof failed: {:?}", proof.err());
    }

    #[test]
    fn test_prove_and_verify() {
        // Simple ROM
        let rom = vec![0x60, 0x05, 0x12, 0x00];

        let mut vm = Worms8::with_seed(12345);
        vm.load_rom(&rom);

        let trace = generate_trace(&mut vm, &rom, 10);
        let proof = prove_execution(&trace, &rom).expect("Proving failed");

        // Verify the proof
        let result = super::super::verify::verify_proof(&proof, &rom);
        assert!(result.is_ok(), "Verification failed: {:?}", result);
    }

    #[test]
    fn test_verify_wrong_rom_fails() {
        let rom = vec![0x60, 0x05, 0x12, 0x00];
        let wrong_rom = vec![0x60, 0x06, 0x12, 0x00]; // Different immediate value

        let mut vm = Worms8::with_seed(12345);
        vm.load_rom(&rom);

        let trace = generate_trace(&mut vm, &rom, 10);
        let proof = prove_execution(&trace, &rom).expect("Proving failed");

        // Verify with wrong ROM should fail
        let result = super::super::verify::verify_proof(&proof, &wrong_rom);
        assert!(result.is_err(), "Should fail with wrong ROM");
    }

    #[test]
    fn test_tampered_proof_fails() {
        let rom = vec![0x60, 0x05, 0x12, 0x00];

        let mut vm = Worms8::with_seed(12345);
        vm.load_rom(&rom);

        let trace = generate_trace(&mut vm, &rom, 10);
        let mut proof = prove_execution(&trace, &rom).expect("Proving failed");

        // Tamper with proof data (after the header)
        let tamper_pos = 50.min(proof.stark_proof_bytes.len() - 1);
        proof.stark_proof_bytes[tamper_pos] ^= 0xFF;

        // Verification should fail
        let result = super::super::verify::verify_proof(&proof, &rom);
        assert!(result.is_err(), "Tampered proof should fail verification");
    }

    #[test]
    fn test_proof_public_data() {
        let rom = vec![
            0x60, 0x42, // LD V0, 0x42
            0x61, 0x10, // LD V1, 0x10
            0x00, 0x00, // HALT
        ];

        let mut vm = Worms8::with_seed(99);
        vm.load_rom(&rom);

        let trace = generate_trace(&mut vm, &rom, 10);
        let proof = prove_execution(&trace, &rom).expect("Proving failed");

        // Check public data
        assert_eq!(proof.public_data.initial_pc, 0x200);
        assert_eq!(proof.public_data.initial_v_registers[0], 0);
        assert_eq!(proof.public_data.initial_v_registers[1], 0);

        // After execution, V0 should be 0x42, V1 should be 0x10
        assert_eq!(proof.public_data.final_v_registers[0], 0x42);
        assert_eq!(proof.public_data.final_v_registers[1], 0x10);
    }

    #[test]
    fn test_claim_sizes() {
        let rom = vec![0x60, 0x05, 0x12, 0x00];

        let mut vm = Worms8::with_seed(12345);
        vm.load_rom(&rom);

        let trace = generate_trace(&mut vm, &rom, 10);
        let proof = prove_execution(&trace, &rom).expect("Proving failed");

        // All log sizes should be at least MIN_LOG_SIZE (4)
        assert!(proof.claim.cpu_log_size >= 4);
        assert!(proof.claim.memory_log_size >= 4);
        assert!(proof.claim.display_log_size >= 4);
        assert!(proof.claim.terrain_log_size >= 4);
    }
}
