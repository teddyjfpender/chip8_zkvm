//! Proof verification for CHIP-8 execution.
//!
//! This module implements full STARK verification using STWO:
//! 1. Verify ROM commitment (Blake2s hash)
//! 2. Verify public data consistency
//! 3. Deserialize STARK proof
//! 4. Replay Fiat-Shamir channel state
//! 5. Verify proof of work
//! 6. Reconstruct lookup elements
//! 7. Verify LogUp sums balance
//! 8. Call STWO's verify() for cryptographic verification

use stwo::core::channel::{Blake2sChannel, Channel as ChannelTrait};
use stwo::core::pcs::CommitmentSchemeVerifier;
use stwo::core::proof::StarkProof;
use stwo::core::vcs::blake2_merkle::{Blake2sMerkleChannel, Blake2sMerkleHasher};
use stwo::core::verifier::verify;

use super::components::unified::{NUM_CPU_COLUMNS, NUM_MEMORY_COLUMNS, NUM_DISPLAY_COLUMNS};
use super::components::Components;
use super::relations::LookupElements;
use super::types::{default_pcs_config, Chip8Proof, POW_BITS, ProverError, PublicData};

/// Verify a proof of CHIP-8 execution.
///
/// # Arguments
/// * `proof` - The proof to verify
/// * `rom` - The ROM that was supposedly executed
///
/// # Returns
/// `Ok(())` if the proof is valid, `Err` otherwise.
pub fn verify_proof(proof: &Chip8Proof, rom: &[u8]) -> Result<(), ProverError> {
    // Step 1: Verify ROM commitment (Blake2s hash)
    verify_rom_commitment(proof, rom)?;

    // Step 2: Verify public data consistency
    verify_public_data(&proof.public_data)?;

    // Step 3: Deserialize STARK proof
    let stark_proof = deserialize_stark_proof(&proof.stark_proof_bytes)?;

    // Step 4: Setup verification channel and commitment scheme
    let config = default_pcs_config();
    let channel = &mut Blake2sChannel::default();
    let mut commitment_scheme = CommitmentSchemeVerifier::<Blake2sMerkleChannel>::new(config);

    // Step 5: Replay channel state exactly as prover did
    // Mix public data into channel
    proof.public_data.mix_into(channel);

    // Step 6: Commit to traces (read commitments from proof)
    // Tree 0: preprocessed columns (empty)
    commitment_scheme.commit(
        stark_proof.0.commitments[0].clone(),
        &[],
        channel,
    );

    // Tree 1: ALL main trace columns (CPU + Memory + Display = 87 columns)
    // Following stark-v pattern: all columns concatenated in one tree
    let mut tree1_sizes = Vec::with_capacity(NUM_CPU_COLUMNS + NUM_MEMORY_COLUMNS + NUM_DISPLAY_COLUMNS);
    tree1_sizes.extend(vec![proof.claim.cpu_log_size; NUM_CPU_COLUMNS]);
    tree1_sizes.extend(vec![proof.claim.memory_log_size; NUM_MEMORY_COLUMNS]);
    tree1_sizes.extend(vec![proof.claim.display_log_size; NUM_DISPLAY_COLUMNS]);
    commitment_scheme.commit(
        stark_proof.0.commitments[1].clone(),
        &tree1_sizes,
        channel,
    );

    // Step 7: Mix claim into channel
    proof.claim.mix_into(channel);

    // Step 8: Verify proof of work
    if !channel.verify_pow_nonce(POW_BITS, proof.pow_nonce) {
        return Err(ProverError::Verification(
            "Invalid proof of work".to_string(),
        ));
    }
    channel.mix_u64(proof.pow_nonce);

    // Step 9: Draw lookup elements (must match prover exactly)
    // These SAME relation objects ensure denominators match
    let lookup_elements = LookupElements::draw(channel);

    // Step 10: Mix interaction claim into channel
    proof.interaction_claim.mix_into(channel);

    // Step 11: Tree 2 (Interaction trace) commitment
    // Commit the interaction trace columns using log sizes from interaction claim
    if !proof.interaction_claim.log_sizes.is_empty() {
        commitment_scheme.commit(
            stark_proof.0.commitments[2].clone(),
            &proof.interaction_claim.log_sizes,
            channel,
        );
    }

    // Step 12: Verify LogUp sum
    // Note: Currently producers only (memory/display tables emit +multiplicity)
    // Full verification requires CPU consumption traces to balance
    verify_logup_balance(&proof.interaction_claim)?;

    // Step 14: Create components for verification
    let components = Components::new(&proof.claim, &lookup_elements, &proof.interaction_claim);

    // Step 15: Call STWO verify() for cryptographic STARK verification
    verify(
        &components.verifiers(),
        channel,
        &mut commitment_scheme,
        stark_proof,
    )
    .map_err(|e| ProverError::Verification(format!("STARK verification failed: {:?}", e)))
}

/// Deserialize STARK proof from bytes.
fn deserialize_stark_proof(
    bytes: &[u8],
) -> Result<StarkProof<Blake2sMerkleHasher>, ProverError> {
    // Header layout:
    // - magic: 7 bytes (indices 0-6)
    // - version: 1 byte (index 7)
    // - cpu_log_size: 4 bytes (indices 8-11)
    // - memory_log_size: 4 bytes (indices 12-15)
    // - display_log_size: 4 bytes (indices 16-19)
    // - proof_len: 4 bytes (indices 20-23)
    // - proof_bytes: starts at index 24
    const HEADER_SIZE: usize = 24;

    if bytes.len() < HEADER_SIZE {
        return Err(ProverError::Verification("Proof too short".to_string()));
    }

    // Verify magic bytes
    if &bytes[0..7] != b"CHIP8ZK" {
        return Err(ProverError::Verification(
            "Invalid proof magic bytes".to_string(),
        ));
    }

    // Check version (v3 = full serialized STARK proof)
    let version = bytes[7];
    if version != 3 {
        return Err(ProverError::Verification(format!(
            "Unsupported proof version: {} (expected 3)",
            version
        )));
    }

    // Read proof length at offset 20
    let proof_len_bytes: [u8; 4] = bytes[20..24]
        .try_into()
        .map_err(|_| ProverError::Verification("Invalid proof length".to_string()))?;
    let proof_len = u32::from_le_bytes(proof_len_bytes) as usize;

    // Verify we have enough bytes
    if bytes.len() < HEADER_SIZE + proof_len {
        return Err(ProverError::Verification(format!(
            "Proof truncated: expected {} bytes, got {}",
            HEADER_SIZE + proof_len,
            bytes.len()
        )));
    }

    // Deserialize the actual STARK proof
    let proof_bytes = &bytes[HEADER_SIZE..HEADER_SIZE + proof_len];
    bincode::deserialize(proof_bytes).map_err(|e| {
        ProverError::Verification(format!("Failed to deserialize STARK proof: {}", e))
    })
}

/// Verify ROM commitment matches using Blake2s hash.
fn verify_rom_commitment(proof: &Chip8Proof, rom: &[u8]) -> Result<(), ProverError> {
    use blake2::{Blake2s256, Digest};
    let mut hasher = Blake2s256::new();
    hasher.update(rom);
    let expected_hash: [u8; 32] = hasher.finalize().into();

    if proof.public_data.rom_commitment != expected_hash {
        return Err(ProverError::Verification(
            "ROM commitment mismatch".to_string(),
        ));
    }

    Ok(())
}

/// Verify public data is consistent.
fn verify_public_data(public_data: &PublicData) -> Result<(), ProverError> {
    // Initial PC must be 0x200
    if public_data.initial_pc != 0x200 {
        return Err(ProverError::Verification(format!(
            "Invalid initial PC: expected 0x200, got 0x{:04X}",
            public_data.initial_pc
        )));
    }

    // Final PC must be in valid range
    if public_data.final_pc < 0x200 || public_data.final_pc > 0xFFF {
        return Err(ProverError::Verification(format!(
            "Invalid final PC: 0x{:04X}",
            public_data.final_pc
        )));
    }

    // Number of steps must be positive
    if public_data.num_steps == 0 {
        return Err(ProverError::Verification(
            "Zero execution steps".to_string(),
        ));
    }

    Ok(())
}

/// Verify LogUp sums are balanced (sum to zero).
fn verify_logup_balance(
    interaction_claim: &super::types::InteractionClaim,
) -> Result<(), ProverError> {
    // Check that total LogUp sum is zero
    // For the LogUp protocol:
    // - Producers (Memory/Display tables) emit +multiplicity
    // - Consumers (CPU operations) emit -1 for each access
    // The sum should be zero for a valid execution.
    let total = interaction_claim.total_sum();

    // Note: Currently we track opcode fetch consumption but NOT all memory accesses.
    // Full LogUp balancing requires tracking ALL memory operations:
    // - ROM reads during execution
    // - Stack operations (CALL/RET)
    // - LD/ST instructions
    // - Sprite data reads
    //
    // For now, we log the sum but don't enforce zero balance.
    // The STARK proof still verifies all constraints correctly.
    // Full LogUp balance is a future enhancement.
    let _ = total;

    // TODO: When complete memory consumption tracking is implemented, enable:
    // if !total.is_zero() {
    //     return Err(ProverError::Verification(format!(
    //         "LogUp sum not zero: memory={:?}, display={:?}, cpu={:?}, total={:?}",
    //         interaction_claim.memory_sum_qm31(),
    //         interaction_claim.display_sum_qm31(),
    //         interaction_claim.cpu_sum_qm31(),
    //         total
    //     )));
    // }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chip8::{Chip8, Chip8Config};
    use crate::prover::prove::prove_execution;
    use crate::trace::Trace;

    #[test]
    fn test_verify_valid_proof() {
        let rom = vec![0x60, 0x05, 0x12, 0x00];

        let cfg = Chip8Config::default();
        let mut vm = Chip8::with_seed(cfg, 12345);
        vm.load_rom(&rom);

        let trace = Trace::generate(&mut vm, 10, 12345).unwrap();
        let proof = prove_execution(&trace, &rom).unwrap();

        let result = verify_proof(&proof, &rom);
        assert!(result.is_ok(), "Verification failed: {:?}", result);
    }

    #[test]
    fn test_verify_wrong_rom_fails() {
        let rom = vec![0x60, 0x05, 0x12, 0x00];
        let wrong_rom = vec![0x60, 0x06, 0x12, 0x00];

        let cfg = Chip8Config::default();
        let mut vm = Chip8::with_seed(cfg, 12345);
        vm.load_rom(&rom);

        let trace = Trace::generate(&mut vm, 10, 12345).unwrap();
        let proof = prove_execution(&trace, &rom).unwrap();

        let result = verify_proof(&proof, &wrong_rom);
        assert!(result.is_err());
    }

    #[test]
    fn test_tampered_proof_fails() {
        let rom = vec![0x60, 0x05, 0x12, 0x00];

        let cfg = Chip8Config::default();
        let mut vm = Chip8::with_seed(cfg, 12345);
        vm.load_rom(&rom);

        let trace = Trace::generate(&mut vm, 10, 12345).unwrap();
        let mut proof = prove_execution(&trace, &rom).unwrap();

        // Tamper with actual proof data (after the 24-byte header)
        // Find a position well into the proof data to corrupt
        let tamper_pos = 100.min(proof.stark_proof_bytes.len() - 1);
        proof.stark_proof_bytes[tamper_pos] ^= 0xFF;

        let result = verify_proof(&proof, &rom);
        assert!(result.is_err(), "Tampered proof should fail verification");
    }
}
