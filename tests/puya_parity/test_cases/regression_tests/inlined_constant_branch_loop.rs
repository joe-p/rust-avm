#![no_std]

use avm_sdk::{assert, scratch};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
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

#[avm_sdk::contract(scratch_slots = "0,1")]
pub struct InlinedConstantBranchLoop;

#[avm_sdk::contract]
impl InlinedConstantBranchLoop {
    #[avm_sdk::approval]
    pub fn approval_program(&self) -> bool {
        assert(count_odd(false) == 3);
        true
    }

    #[avm_sdk::clear]
    pub fn clear_state_program(&self) -> bool {
        true
    }
}
