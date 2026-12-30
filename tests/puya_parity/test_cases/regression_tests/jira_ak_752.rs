#![no_std]

use puya_sdk::{Bytes, DynamicArray, StaticArray, arc4};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

pub type Bytes32 = StaticArray<arc4::Byte, 32>;

#[puya_sdk::contract]
pub struct Verifier;

#[puya_sdk::contract]
impl Verifier {
    #[puya_sdk::method]
    pub fn verify(&self, proof: DynamicArray<Bytes32>) -> Bytes {
        let x = proof.get(8).as_bytes();
        let y = proof.get(6).as_bytes().concat(proof.get(7).as_bytes());
        let z = proof.get(7).as_bytes().concat(proof.get(8).as_bytes());
        x.concat(y).concat(z)
    }
}
