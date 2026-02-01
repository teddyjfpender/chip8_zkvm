//! Proof verification for WORMS-8 execution.
//!
//! This module implements the STARK verification pipeline:
//! 1. Verify ROM commitment
//! 2. Replay Fiat-Shamir channel state
//! 3. Verify proof of work
//! 4. Verify LogUp balance
//! 5. Verify STARK proof

use blake2::{Blake2s256, Digest};
use num_traits::Zero;
use stwo::core::channel::{Blake2sChannel, Channel as ChannelTrait};
use stwo::core::vcs::blake2_merkle::Blake2sMerkleChannel;
use stwo::core::verifier::verify;

use super::components::Worms8Components;
use super::relations::Worms8LookupElements;
use super::types::{default_pcs_config, EpochProof, EpochPublicData, Worms8Proof, Worms8ProverError, POW_BITS};

/// Verify a WORMS-8 proof.
///
/// # Arguments
/// * `proof` - The proof to verify
/// * `rom` - The ROM bytes that were claimed to be executed
///
/// # Returns
/// `Ok(())` if the proof is valid, `Err` otherwise.
pub fn verify_proof(proof: &Worms8Proof, rom: &[u8]) -> Result<(), Worms8ProverError> {
    // Step 1: Verify ROM commitment
    verify_rom_commitment(proof, rom)?;

    // Step 2: Verify public data consistency
    verify_public_data(&proof.public_data)?;

    // Step 3: Deserialize STARK proof
    let stark_proof = deserialize_stark_proof(&proof.stark_proof_bytes)?;

    // Step 4: Setup verification channel (replay prover's channel state)
    let config = default_pcs_config();
    let channel = &mut Blake2sChannel::default();
    let mut commitment_scheme =
        stwo::core::pcs::CommitmentSchemeVerifier::<Blake2sMerkleChannel>::new(config);

    // Step 5: Replay channel state exactly as prover did
    proof.public_data.mix_into(channel);

    // Commit to traces (Tree 0: empty preprocessed)
    commitment_scheme.commit(stark_proof.0.commitments[0].clone(), &[], channel);

    // Tree 1: Main trace columns
    let cpu_sizes = vec![proof.claim.cpu_log_size; super::columns::cpu::NUM_COLUMNS];
    let memory_sizes = vec![proof.claim.memory_log_size; super::columns::memory::NUM_COLUMNS];
    let display_sizes = vec![proof.claim.display_log_size; super::columns::display::NUM_COLUMNS];
    let terrain_sizes = vec![proof.claim.terrain_log_size; super::columns::terrain::NUM_COLUMNS];

    let mut all_sizes = cpu_sizes;
    all_sizes.extend(memory_sizes);
    all_sizes.extend(display_sizes);
    all_sizes.extend(terrain_sizes);

    commitment_scheme.commit(stark_proof.0.commitments[1].clone(), &all_sizes, channel);

    // Mix claim
    proof.claim.mix_into(channel);

    // Step 6: Verify proof of work
    if !channel.verify_pow_nonce(POW_BITS, proof.pow_nonce) {
        return Err(Worms8ProverError::Verification("Invalid proof of work".into()));
    }
    channel.mix_u64(proof.pow_nonce);

    // Step 7: Draw lookup elements (must match prover)
    let lookup_elements = Worms8LookupElements::draw(channel);

    // Mix interaction claim
    proof.interaction_claim.mix_into(channel);

    // Step 8: Verify LogUp sum is zero
    let total_sum = proof.interaction_claim.total_sum();
    if !total_sum.is_zero() {
        return Err(Worms8ProverError::Verification("LogUp sum not zero".into()));
    }

    // Tree 2: Interaction trace (if present)
    if stark_proof.0.commitments.len() > 2 && !proof.interaction_claim.log_sizes.is_empty() {
        commitment_scheme.commit(
            stark_proof.0.commitments[2].clone(),
            &proof.interaction_claim.log_sizes,
            channel,
        );
    }

    // Step 9: Create components for verification
    let components = Worms8Components::new(&proof.claim, &lookup_elements, &proof.interaction_claim);

    // Step 10: Call STWO verify
    verify(&components.verifiers(), channel, &mut commitment_scheme, stark_proof)
        .map_err(|e| Worms8ProverError::Verification(format!("{:?}", e)))
}

/// Verify an epoch proof.
///
/// # Arguments
/// * `proof` - The epoch proof to verify
/// * `rom` - The ROM bytes that were claimed to be executed
/// * `prev_proof` - Optional previous epoch proof for chain verification
///
/// # Returns
/// `Ok(())` if the proof is valid, `Err` otherwise.
pub fn verify_epoch_proof(
    proof: &EpochProof,
    rom: &[u8],
    prev_proof: Option<&EpochProof>,
) -> Result<(), Worms8ProverError> {
    // Step 1: Verify ROM commitment
    verify_epoch_rom_commitment(proof, rom)?;

    // Step 2: Verify epoch public data consistency
    verify_epoch_public_data(&proof.epoch_data)?;

    // Step 3: Verify chain linkage with previous proof
    verify_epoch_chain_linkage(proof, prev_proof)?;

    // Step 4: Deserialize STARK proof
    let stark_proof = deserialize_epoch_stark_proof(&proof.stark_proof_bytes)?;

    // Step 5: Setup verification channel (replay prover's channel state)
    let config = default_pcs_config();
    let channel = &mut Blake2sChannel::default();
    let mut commitment_scheme =
        stwo::core::pcs::CommitmentSchemeVerifier::<Blake2sMerkleChannel>::new(config);

    // Step 6: Replay channel state exactly as prover did (with epoch data)
    proof.epoch_data.mix_into(channel);

    // Commit to traces (Tree 0: empty preprocessed)
    commitment_scheme.commit(stark_proof.0.commitments[0].clone(), &[], channel);

    // Tree 1: Main trace columns
    let cpu_sizes = vec![proof.claim.cpu_log_size; super::columns::cpu::NUM_COLUMNS];
    let memory_sizes = vec![proof.claim.memory_log_size; super::columns::memory::NUM_COLUMNS];
    let display_sizes = vec![proof.claim.display_log_size; super::columns::display::NUM_COLUMNS];
    let terrain_sizes = vec![proof.claim.terrain_log_size; super::columns::terrain::NUM_COLUMNS];

    let mut all_sizes = cpu_sizes;
    all_sizes.extend(memory_sizes);
    all_sizes.extend(display_sizes);
    all_sizes.extend(terrain_sizes);

    commitment_scheme.commit(stark_proof.0.commitments[1].clone(), &all_sizes, channel);

    // Mix claim
    proof.claim.mix_into(channel);

    // Step 7: Verify proof of work
    if !channel.verify_pow_nonce(POW_BITS, proof.pow_nonce) {
        return Err(Worms8ProverError::Verification("Invalid proof of work".into()));
    }
    channel.mix_u64(proof.pow_nonce);

    // Step 8: Draw lookup elements (must match prover)
    let lookup_elements = Worms8LookupElements::draw(channel);

    // Mix interaction claim
    proof.interaction_claim.mix_into(channel);

    // Step 9: Verify LogUp sum is zero
    let total_sum = proof.interaction_claim.total_sum();
    if !total_sum.is_zero() {
        return Err(Worms8ProverError::Verification("LogUp sum not zero".into()));
    }

    // Tree 2: Interaction trace (if present)
    if stark_proof.0.commitments.len() > 2 && !proof.interaction_claim.log_sizes.is_empty() {
        commitment_scheme.commit(
            stark_proof.0.commitments[2].clone(),
            &proof.interaction_claim.log_sizes,
            channel,
        );
    }

    // Step 10: Create components for verification
    let components = Worms8Components::new(&proof.claim, &lookup_elements, &proof.interaction_claim);

    // Step 11: Call STWO verify
    verify(&components.verifiers(), channel, &mut commitment_scheme, stark_proof)
        .map_err(|e| Worms8ProverError::Verification(format!("{:?}", e)))
}

/// Verify ROM commitment for epoch proof.
fn verify_epoch_rom_commitment(
    proof: &EpochProof,
    rom: &[u8],
) -> Result<(), Worms8ProverError> {
    let mut hasher = Blake2s256::new();
    hasher.update(rom);
    let computed_hash: [u8; 32] = hasher.finalize().into();

    if computed_hash != proof.epoch_data.base.rom_commitment {
        return Err(Worms8ProverError::Verification(
            "ROM commitment mismatch".into(),
        ));
    }

    Ok(())
}

/// Verify epoch public data consistency.
fn verify_epoch_public_data(
    epoch_data: &EpochPublicData,
) -> Result<(), Worms8ProverError> {
    // Verify initial PC is valid
    if epoch_data.base.initial_pc < 0x200 {
        return Err(Worms8ProverError::Verification(
            "Invalid initial PC".into(),
        ));
    }

    // Verify num_steps > 0
    if epoch_data.base.num_steps == 0 {
        return Err(Worms8ProverError::Verification(
            "Zero execution steps".into(),
        ));
    }

    // Verify turn range is valid
    if epoch_data.start_turn > epoch_data.end_turn {
        return Err(Worms8ProverError::Verification(
            "Invalid turn range: start > end".into(),
        ));
    }

    Ok(())
}

/// Verify chain linkage between epochs.
fn verify_epoch_chain_linkage(
    proof: &EpochProof,
    prev_proof: Option<&EpochProof>,
) -> Result<(), Worms8ProverError> {
    match (proof.epoch_data.is_genesis(), prev_proof) {
        // Genesis epoch should have zero prev_proof_hash and no previous proof
        (true, None) => {
            if proof.epoch_data.prev_proof_hash != [0u8; 32] {
                return Err(Worms8ProverError::Verification(
                    "Genesis epoch has non-zero prev_proof_hash".into(),
                ));
            }
            Ok(())
        }
        // Genesis with a previous proof is invalid
        (true, Some(_)) => {
            Err(Worms8ProverError::Verification(
                "Genesis epoch should not have a previous proof".into(),
            ))
        }
        // Non-genesis without previous proof is invalid
        (false, None) => {
            Err(Worms8ProverError::Verification(
                "Non-genesis epoch requires previous proof for verification".into(),
            ))
        }
        // Non-genesis with previous proof - verify linkage
        (false, Some(prev)) => {
            // Verify prev_proof_hash matches
            let expected_hash = prev.proof_hash();
            if proof.epoch_data.prev_proof_hash != expected_hash {
                return Err(Worms8ProverError::Verification(
                    "prev_proof_hash does not match previous proof".into(),
                ));
            }

            // Verify state continuity: start_state_hash should match prev end_state_hash
            if proof.epoch_data.start_state_hash != prev.epoch_data.end_state_hash {
                return Err(Worms8ProverError::Verification(
                    "State discontinuity: start_state_hash != previous end_state_hash".into(),
                ));
            }

            // Verify epoch_id is sequential
            if proof.epoch_data.epoch_id != prev.epoch_data.epoch_id + 1 {
                return Err(Worms8ProverError::Verification(
                    "Epoch ID is not sequential".into(),
                ));
            }

            // Verify turn continuity
            if proof.epoch_data.start_turn != prev.epoch_data.end_turn {
                return Err(Worms8ProverError::Verification(
                    "Turn discontinuity: start_turn != previous end_turn".into(),
                ));
            }

            Ok(())
        }
    }
}

/// Deserialize epoch STARK proof from bytes.
fn deserialize_epoch_stark_proof(
    bytes: &[u8],
) -> Result<
    stwo::core::proof::StarkProof<stwo::core::vcs::blake2_merkle::Blake2sMerkleHasher>,
    Worms8ProverError,
> {
    // Check magic bytes
    if bytes.len() < 8 || &bytes[0..8] != b"WORMS8EP" {
        return Err(Worms8ProverError::Verification("Invalid epoch proof magic bytes".into()));
    }

    // Check version
    let version = bytes[8];
    if version != 1 {
        return Err(Worms8ProverError::Verification(format!(
            "Unsupported epoch proof version: {}",
            version
        )));
    }

    // Skip header: magic(8) + version(1) + epoch_id(4) + start_turn(4) + end_turn(4) + claim_sizes(16) = 37 bytes
    let header_size = 8 + 1 + 4 + 4 + 4 + 16;
    if bytes.len() < header_size + 4 {
        return Err(Worms8ProverError::Verification("Epoch proof too short".into()));
    }

    // Read proof length
    let proof_len =
        u32::from_le_bytes(bytes[header_size..header_size + 4].try_into().unwrap()) as usize;

    let proof_start = header_size + 4;
    let proof_end = proof_start + proof_len;

    if bytes.len() < proof_end {
        return Err(Worms8ProverError::Verification(
            "Epoch proof data truncated".into(),
        ));
    }

    let proof_bytes = &bytes[proof_start..proof_end];

    bincode::deserialize(proof_bytes).map_err(|e| {
        Worms8ProverError::Verification(format!("Failed to deserialize epoch proof: {}", e))
    })
}

/// Verify ROM commitment using Blake2s.
fn verify_rom_commitment(
    proof: &Worms8Proof,
    rom: &[u8],
) -> Result<(), Worms8ProverError> {
    let mut hasher = Blake2s256::new();
    hasher.update(rom);
    let computed_hash: [u8; 32] = hasher.finalize().into();

    if computed_hash != proof.public_data.rom_commitment {
        return Err(Worms8ProverError::Verification(
            "ROM commitment mismatch".into(),
        ));
    }

    Ok(())
}

/// Verify public data consistency.
fn verify_public_data(
    public_data: &super::types::Worms8PublicData,
) -> Result<(), Worms8ProverError> {
    // Verify initial PC is valid
    if public_data.initial_pc < 0x200 {
        return Err(Worms8ProverError::Verification(
            "Invalid initial PC".into(),
        ));
    }

    // Verify num_steps > 0
    if public_data.num_steps == 0 {
        return Err(Worms8ProverError::Verification(
            "Zero execution steps".into(),
        ));
    }

    Ok(())
}

/// Deserialize STARK proof from bytes.
fn deserialize_stark_proof(
    bytes: &[u8],
) -> Result<
    stwo::core::proof::StarkProof<stwo::core::vcs::blake2_merkle::Blake2sMerkleHasher>,
    Worms8ProverError,
> {
    // Check magic bytes
    if bytes.len() < 8 || &bytes[0..8] != b"WORMS8ZK" {
        return Err(Worms8ProverError::Verification("Invalid magic bytes".into()));
    }

    // Check version
    let version = bytes[8];
    if version != 1 {
        return Err(Worms8ProverError::Verification(format!(
            "Unsupported proof version: {}",
            version
        )));
    }

    // Skip header: magic(8) + version(1) + claim_sizes(16) = 25 bytes
    let header_size = 8 + 1 + 16;
    if bytes.len() < header_size + 4 {
        return Err(Worms8ProverError::Verification("Proof too short".into()));
    }

    // Read proof length
    let proof_len =
        u32::from_le_bytes(bytes[header_size..header_size + 4].try_into().unwrap()) as usize;

    let proof_start = header_size + 4;
    let proof_end = proof_start + proof_len;

    if bytes.len() < proof_end {
        return Err(Worms8ProverError::Verification(
            "Proof data truncated".into(),
        ));
    }

    let proof_bytes = &bytes[proof_start..proof_end];

    bincode::deserialize(proof_bytes).map_err(|e| {
        Worms8ProverError::Verification(format!("Failed to deserialize proof: {}", e))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_verify_rom_commitment_mismatch() {
        let mut proof = Worms8Proof {
            public_data: super::super::types::Worms8PublicData {
                initial_pc: 0x200,
                final_pc: 0x200,
                num_steps: 1,
                initial_v_registers: [0; 16],
                final_v_registers: [0; 16],
                initial_x_registers: [0; 4],
                final_x_registers: [0; 4],
                initial_acc: 0,
                final_acc: 0,
                initial_i: 0,
                final_i: 0,
                rom_commitment: [0; 32],
                rng_seed: 0,
                terrain_seed: 0,
            },
            claim: super::super::types::Worms8Claim {
                cpu_log_size: 4,
                memory_log_size: 4,
                display_log_size: 4,
                terrain_log_size: 4,
            },
            interaction_claim: super::super::types::Worms8InteractionClaim::default(),
            stark_proof_bytes: vec![],
            pow_nonce: 0,
        };

        // Set a fake ROM commitment
        proof.public_data.rom_commitment = [1; 32];

        // Verify with different ROM should fail
        let rom = vec![0u8; 10];
        let result = verify_rom_commitment(&proof, &rom);

        assert!(result.is_err());
    }

    #[test]
    fn test_verify_public_data_invalid_pc() {
        let public_data = super::super::types::Worms8PublicData {
            initial_pc: 0x100, // Invalid - below 0x200
            final_pc: 0x200,
            num_steps: 1,
            initial_v_registers: [0; 16],
            final_v_registers: [0; 16],
            initial_x_registers: [0; 4],
            final_x_registers: [0; 4],
            initial_acc: 0,
            final_acc: 0,
            initial_i: 0,
            final_i: 0,
            rom_commitment: [0; 32],
            rng_seed: 0,
            terrain_seed: 0,
        };

        let result = verify_public_data(&public_data);
        assert!(result.is_err());
    }

    #[test]
    fn test_deserialize_invalid_magic() {
        let bytes = b"INVALID!";
        let result = deserialize_stark_proof(bytes);
        assert!(result.is_err());
    }
}
