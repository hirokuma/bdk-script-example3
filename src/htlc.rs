//! HTLC script construction and validation logic for P2WSH and P2TR.

use bitcoin::ScriptBuf;
use bitcoin::blockdata::locktime::absolute::LockTime;
use bitcoin::hashes::{Hash, sha256};
use bitcoin::script::Builder;

/// Construct a P2WSH HTLC script.
pub fn create_wsh_htlc_script(
    preimage_hash: sha256::Hash,
    receiver_pubkey: &bitcoin::PublicKey,
    sender_pubkey: &bitcoin::PublicKey,
    locktime: LockTime,
) -> ScriptBuf {
    Builder::new()
        .push_opcode(bitcoin::opcodes::all::OP_IF)
        .push_opcode(bitcoin::opcodes::all::OP_SHA256)
        .push_slice(preimage_hash.as_byte_array())
        .push_opcode(bitcoin::opcodes::all::OP_EQUALVERIFY)
        .push_key(receiver_pubkey)
        .push_opcode(bitcoin::opcodes::all::OP_ELSE)
        .push_lock_time(locktime)
        .push_opcode(bitcoin::opcodes::all::OP_CLTV)
        .push_opcode(bitcoin::opcodes::all::OP_DROP)
        .push_key(sender_pubkey)
        .push_opcode(bitcoin::opcodes::all::OP_ENDIF)
        .into_script()
}

/// Validate that a preimage satisfies the hash and checks size 32.
pub fn validate_preimage(preimage: &[u8], expected_hash: &sha256::Hash) -> bool {
    if preimage.len() != 32 {
        return false;
    }
    let h = sha256::Hash::hash(preimage);
    h == *expected_hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preimage_validation() {
        let preimage = [1u8; 32];
        let hash = sha256::Hash::hash(&preimage);
        assert!(validate_preimage(&preimage, &hash));
        assert!(!validate_preimage(&[1u8; 31], &hash));
        assert!(!validate_preimage(&[1u8; 33], &hash));
        let wrong_preimage = [2u8; 32];
        assert!(!validate_preimage(&wrong_preimage, &hash));
    }
}
