// SPDX-License-Identifier: MIT
//! Deterministic NIP-01 event construction for local fixtures only.
use secp256k1::{Keypair, Secp256k1, SecretKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const TIME: u64 = 1_733_456_789;
pub const KIND: u16 = 23334;
pub const CONTENT: &str = "Signing a CKB transaction\n\nIMPORTANT: Please verify the integrity and authenticity of connected Nostr client before signing this message\n";

pub fn public(key: &SecretKey) -> [u8; 32] {
    key.x_only_public_key(&Secp256k1::new()).0.serialize()
}
pub fn event(key: &SecretKey, kind: u16, tags: Value, content: &str) -> Value {
    let secp = Secp256k1::new();
    let pair = Keypair::from_secret_key(&secp, key);
    let pk = hex::encode(public(key));
    let serialized = serde_json::to_vec(&json!([0, pk, TIME, kind, tags, content])).unwrap();
    let id = Sha256::digest(&serialized);
    let signature = secp.sign_schnorr_no_aux_rand(&id, &pair);
    secp.verify_schnorr(&signature, &id, &pair.x_only_public_key().0).unwrap();
    json!({"pubkey":pk,"kind":kind,"created_at":TIME,"tags":tags,"content":content,"id":hex::encode(id),"sig":signature.to_string()})
}

pub fn binding(key: &SecretKey, origin: &[u8]) -> Value {
    event(key, 0, json!([["ckb_global_unique_id", hex::encode(origin)]]), "Bound record")
}
pub fn authorization(key: &SecretKey, digest: &[u8]) -> Value {
    event(key, KIND, json!([["ckb_sighash_all", hex::encode(digest)]]), CONTENT)
}

// The caller supplies the serialized zeroed first witness, then remaining
// group witnesses and all extra witnesses in their original order.
pub fn preimage(tx_hash: &[u8], witnesses: &[Vec<u8>]) -> Vec<u8> {
    let mut raw = tx_hash.to_vec();
    for witness in witnesses {
        raw.extend((witness.len() as u64).to_le_bytes());
        raw.extend(witness);
    }
    raw
}
