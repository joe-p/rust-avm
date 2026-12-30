#![no_std]

use puya_sdk::{assert, contract, ops, scratch, tx};

#[contract(scratch_slots = "0")]
pub struct ScratchStoreOrder;

#[contract]
impl ScratchStoreOrder {
    pub fn approval_program(&mut self) -> bool {
        let (hi, lo) = ops::addw(tx::num_app_args(), 67);
        scratch::store_u64(0, hi);
        scratch::store_u64(0, lo);
        assert(scratch::load_u64(0) == 67);
        true
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
