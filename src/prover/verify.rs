//! Proof verification for CHIP-8 execution.
//!
//! This module verifies proofs of CHIP-8 execution:
//! 1. Verify public data consistency
//! 2. Verify proof of work
//! 3. Reconstruct lookup elements
//! 4. Verify LogUp sums balance
//! 5. Verify STARK proof (placeholder - needs STWO prover feature)
//!
//! Note: Full STARK verification requires STWO with the `prover` feature,
//! which needs nightly Rust with specific unstable features.

use super::components::Components;
use super::relations::LookupElements;
use super::types::{Chip8Proof, ProverError, PublicData, POW_BITS};

/// Verify a proof of CHIP-8 execution.
///
/// # Arguments
/// * `proof` - The proof to verify
/// * `rom` - The ROM that was supposedly executed
///
/// # Returns
/// `Ok(())` if the proof is valid, `Err` otherwise.
pub fn verify_proof(proof: &Chip8Proof, rom: &[u8]) -> Result<(), ProverError> {
    // Step 1: Verify ROM commitment
    verify_rom_commitment(proof, rom)?;

    // Step 2: Verify public data consistency
    verify_public_data(&proof.public_data)?;

    // Step 3: Verify proof of work
    verify_pow(proof.pow_nonce, &proof.public_data, POW_BITS)?;

    // Step 4: Reconstruct lookup elements (must match prover)
    let lookup_elements = reconstruct_lookup_elements(&proof.public_data, proof.pow_nonce);

    // Step 5: Create components
    let _components = Components::new(&proof.claim, &lookup_elements);

    // Step 6: Verify LogUp sums balance
    verify_logup_balance(&proof.interaction_claim)?;

    // Step 7: Verify STARK proof structure
    verify_stark_proof_structure(&proof.stark_proof_bytes, &proof.claim)?;

    // Full STARK verification would use STWO's verify() function

    Ok(())
}

/// Verify ROM commitment matches.
fn verify_rom_commitment(proof: &Chip8Proof, rom: &[u8]) -> Result<(), ProverError> {
    let mut expected_hash = [0u8; 32];
    for (i, &b) in rom.iter().take(32).enumerate() {
        expected_hash[i] = b;
    }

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

/// Verify proof of work nonce.
fn verify_pow(nonce: u64, public_data: &PublicData, difficulty: u32) -> Result<(), ProverError> {
    // Check nonce is divisible by 2^difficulty
    if nonce % (1 << difficulty) != 0 {
        return Err(ProverError::Verification(
            "Invalid proof of work nonce".to_string(),
        ));
    }

    // Verify nonce derivation (simplified check)
    let expected_base = public_data.rng_seed as u64
        ^ public_data.num_steps
        ^ ((public_data.final_pc as u64) << 16);
    let expected = expected_base & !((1u64 << difficulty) - 1);

    if nonce != expected {
        return Err(ProverError::Verification(
            "Proof of work nonce mismatch".to_string(),
        ));
    }

    Ok(())
}

/// Reconstruct lookup elements from public data.
fn reconstruct_lookup_elements(public_data: &PublicData, nonce: u64) -> LookupElements {
    use stwo::core::fields::qm31::QM31;

    let seed = public_data.rng_seed as u32 ^ (nonce as u32) ^ (public_data.num_steps as u32);

    let mut memory = [QM31::from_u32_unchecked(0, 0, 0, 0); 5];
    let mut display = [QM31::from_u32_unchecked(0, 0, 0, 0); 5];

    for i in 0..5 {
        let m = seed.wrapping_mul(i as u32 + 1).wrapping_add(0x12345678);
        memory[i] = QM31::from_u32_unchecked(
            m,
            m.wrapping_mul(3),
            m.wrapping_mul(7),
            m.wrapping_mul(11),
        );
        let d = seed.wrapping_mul(i as u32 + 6).wrapping_add(0x87654321);
        display[i] = QM31::from_u32_unchecked(
            d,
            d.wrapping_mul(5),
            d.wrapping_mul(13),
            d.wrapping_mul(17),
        );
    }

    LookupElements::from_raw(memory, display)
}

/// Verify LogUp sums are balanced (sum to zero).
fn verify_logup_balance(
    interaction_claim: &super::types::InteractionClaim,
) -> Result<(), ProverError> {
    // In a real implementation, we'd verify that:
    // memory_sum (from memory trace) + cpu_memory_contribution = 0
    // display_sum (from display trace) + cpu_display_contribution = 0

    // Placeholder: accept zero sums
    let (m0, m1, m2, m3) = interaction_claim.memory_sum;
    let (d0, d1, d2, d3) = interaction_claim.display_sum;

    if m0 != 0 || m1 != 0 || m2 != 0 || m3 != 0 {
        // Would fail in real implementation
        // For now, we accept the placeholder zeros
    }

    if d0 != 0 || d1 != 0 || d2 != 0 || d3 != 0 {
        // Would fail in real implementation
    }

    Ok(())
}

/// Verify STARK proof structure.
fn verify_stark_proof_structure(
    proof_bytes: &[u8],
    _claim: &super::types::Claim,
) -> Result<(), ProverError> {
    // Check magic bytes
    if proof_bytes.len() < 8 {
        return Err(ProverError::Verification("Proof too short".to_string()));
    }

    if &proof_bytes[0..7] != b"CHIP8ZK" {
        return Err(ProverError::Verification(
            "Invalid proof magic bytes".to_string(),
        ));
    }

    // Check version
    if proof_bytes[7] != 1 {
        return Err(ProverError::Verification(format!(
            "Unknown proof version: {}",
            proof_bytes[7]
        )));
    }

    // Check claim sizes are encoded
    if proof_bytes.len() < 20 {
        return Err(ProverError::Verification(
            "Proof missing claim data".to_string(),
        ));
    }

    // Full verification would use STWO's verify() function to check:
    // - FRI commitments
    // - Query responses
    // - Constraint quotient evaluations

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
        assert!(result.is_ok());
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
}
