#![no_std]

use puya_sdk::{Bytes, OpUpFeeSource, contract, crypto, ensure_budget_with_fee_source, method};

#[contract]
pub struct VRFVerifier;

#[contract]
impl VRFVerifier {
    #[method]
    pub fn verify(&self, message: Bytes, proof: Bytes, pk: Bytes) -> (Bytes, bool) {
        ensure_budget_with_fee_source(10_000, OpUpFeeSource::AppAccount);
        crypto::vrf_verify_algorand(message, proof, pk)
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
