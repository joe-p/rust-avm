#![no_std]

use puya_sdk::crypto;
use puya_sdk::{Bytes, contract, method};

#[contract]
pub struct CryptoOps;

#[contract]
impl CryptoOps {
    #[method]
    pub fn hashes(&self, data: Bytes) -> (Bytes, Bytes, Bytes, Bytes) {
        (
            crypto::sha256(data),
            crypto::sha3_256(data),
            crypto::sha512_256(data),
            crypto::keccak256(data),
        )
    }

    #[method]
    pub fn ed25519(&self, data: Bytes, signature: Bytes, public_key: Bytes) -> (bool, bool) {
        let bound = crypto::ed25519_verify(data, signature, public_key);
        let bare = crypto::ed25519_verify_bare(data, signature, public_key);
        (bound, bare)
    }

    #[method]
    pub fn ecdsa(
        &self,
        data: Bytes,
        sig_r: Bytes,
        sig_s: Bytes,
        pubkey_x: Bytes,
        pubkey_y: Bytes,
    ) -> (bool, bool) {
        let k1 = crypto::ecdsa_verify_secp256k1(data, sig_r, sig_s, pubkey_x, pubkey_y);
        let r1 = crypto::ecdsa_verify_secp256r1(data, sig_r, sig_s, pubkey_x, pubkey_y);
        (k1, r1)
    }

    #[method]
    pub fn ecdsa_decompress(&self, compressed_pubkey: Bytes) -> (Bytes, Bytes) {
        crypto::ecdsa_pk_decompress_secp256k1(compressed_pubkey)
    }

    #[method]
    pub fn ecdsa_recover(
        &self,
        digest: Bytes,
        recovery_id: u64,
        sig_r: Bytes,
        sig_s: Bytes,
    ) -> (Bytes, Bytes) {
        crypto::ecdsa_pk_recover_secp256k1(digest, recovery_id, sig_r, sig_s)
    }

    #[method]
    pub fn vrf(&self, message: Bytes, proof: Bytes, public_key: Bytes) -> (Bytes, bool) {
        crypto::vrf_verify_algorand(message, proof, public_key)
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
