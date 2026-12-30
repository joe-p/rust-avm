#![no_std]

use puya_sdk::{Bytes, contract, crypto, method};

#[contract]
pub struct Optimizations;

#[contract]
impl Optimizations {
    #[method]
    pub fn sha256(&self) -> Bytes {
        crypto::sha256(Bytes::from_str("Hello World"))
    }

    #[method]
    pub fn sha3_256(&self) -> Bytes {
        crypto::sha3_256(Bytes::from_str("Hello World"))
    }

    #[method]
    pub fn sha512_256(&self) -> Bytes {
        crypto::sha512_256(Bytes::from_str("Hello World"))
    }

    #[method]
    pub fn keccak256(&self) -> Bytes {
        crypto::keccak256(Bytes::from_str("Hello World"))
    }

    #[method]
    pub fn all(&self, value_to_hash: Bytes) -> (Bytes, Bytes, Bytes, Bytes) {
        (
            crypto::sha256(value_to_hash),
            crypto::sha3_256(value_to_hash),
            crypto::sha512_256(value_to_hash),
            crypto::keccak256(value_to_hash),
        )
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
