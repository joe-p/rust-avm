#![no_std]

use avm_sdk::{Bytes, DynamicArray, StaticArray, arc4};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub type Bytes32 = StaticArray<arc4::Byte, 32>;

#[avm_sdk::contract]
pub struct Verifier;

#[avm_sdk::contract]
impl Verifier {
    #[avm_sdk::method]
    pub fn verify(&self, proof: DynamicArray<Bytes32>) -> Bytes {
        let x = proof.get(8).as_bytes();
        let y = proof.get(6).as_bytes().concat(proof.get(7).as_bytes());
        let z = proof.get(7).as_bytes().concat(proof.get(8).as_bytes());
        x.concat(y).concat(z)
    }
}
