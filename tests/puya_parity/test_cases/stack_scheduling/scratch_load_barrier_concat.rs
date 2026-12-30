#![no_std]

use puya_sdk::{Bytes, log, scratch, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(scratch_slots = "0")]
pub struct ScratchLoadBarrierConcat;

#[puya_sdk::contract]
impl ScratchLoadBarrierConcat {
    #[puya_sdk::approval]
    pub fn approval_program(&self) -> bool {
        scratch::store_bytes(0, tx::app_arg(0));
        let b = Bytes::from_u64(tx::num_app_args());
        scratch::store_bytes(0, tx::app_arg(1));
        let a = scratch::load_bytes(0);
        log(a.concat(b));
        true
    }

    #[puya_sdk::clear]
    pub fn clear_state_program(&self) -> bool {
        true
    }
}
