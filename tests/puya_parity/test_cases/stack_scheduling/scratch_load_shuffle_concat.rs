#![no_std]

use avm_sdk::{Bytes, log, scratch, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(scratch_slots = "0")]
pub struct ScratchLoadShuffleConcat;

#[avm_sdk::contract]
impl ScratchLoadShuffleConcat {
    #[avm_sdk::approval]
    pub fn approval_program(&self) -> bool {
        scratch::store_bytes(0, tx::app_arg(0));
        let b = Bytes::from_u64(tx::num_app_args());
        let a = scratch::load_bytes(0);
        log(a.concat(b));
        true
    }

    #[avm_sdk::clear]
    pub fn clear_state_program(&self) -> bool {
        true
    }
}
