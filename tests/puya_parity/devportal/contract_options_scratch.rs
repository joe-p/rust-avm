#![no_std]

use puya_sdk::{contract, method, scratch};

#[contract(scratch_slots = "200..256")]
pub struct ContractWithScratchReservation;

#[contract]
impl ContractWithScratchReservation {
    #[method]
    pub fn echo(&self, x: u64) -> u64 {
        let mut slot = 200u64;
        while slot < 256 {
            scratch::store_u64(slot, x);
            slot += 1;
        }
        scratch::load_u64(200)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
