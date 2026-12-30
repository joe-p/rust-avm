#![no_std]

use puya_sdk::{assert, scratch};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn count_odd(f: bool) -> u64 {
    if f {
        return 99;
    }
    while scratch::load_u64(0) < 5 {
        scratch::store_u64(0, scratch::load_u64(0) + 1);
        if scratch::load_u64(0) % 2 != 0 {
            scratch::store_u64(1, scratch::load_u64(1) + 1);
            continue;
        }
    }
    scratch::load_u64(1)
}

#[puya_sdk::contract(scratch_slots = "0,1")]
pub struct InlinedConstantBranchLoop;

#[puya_sdk::contract]
impl InlinedConstantBranchLoop {
    #[puya_sdk::approval]
    pub fn approval_program(&self) -> bool {
        assert(count_odd(false) == 3);
        true
    }

    #[puya_sdk::clear]
    pub fn clear_state_program(&self) -> bool {
        true
    }
}
