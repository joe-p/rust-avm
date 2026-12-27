#![no_std]

use avm_sdk::{Arc4Vec, Bytes, FixedBytes, GlobalState, UInt512, contract, crypto, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct MerkleTree {
    pub root: GlobalState<Bytes>,
}

#[contract]
impl MerkleTree {
    #[method(create)]
    pub fn create(&mut self, root: FixedBytes<32>) {
        self.root.set(root.as_bytes());
    }

    #[method]
    pub fn verify(&self, proof: Arc4Vec<FixedBytes<32>>, leaf: FixedBytes<32>) -> bool {
        self.root.get() == compute_root_hash(proof, leaf.as_bytes())
    }
}

#[inline(never)]
fn compute_root_hash(proof: Arc4Vec<FixedBytes<32>>, leaf: Bytes) -> Bytes {
    let mut computed = leaf;
    let len = proof.len();
    let mut idx = 0u64;
    while idx < len {
        computed = hash_pair(computed, proof.get(idx).as_bytes());
        idx += 1;
    }
    computed
}

#[inline(never)]
fn hash_pair(a: Bytes, b: Bytes) -> Bytes {
    let combined = if UInt512::from_bytes_unchecked(a) < UInt512::from_bytes_unchecked(b) {
        a + b
    } else {
        b + a
    };
    crypto::sha256(combined)
}
