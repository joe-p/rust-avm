#![no_std]

use avm_sdk::{Bytes, GlobalState, LocalState};

#[avm_sdk::contract(state_totals(local_bytes = 1, global_uints = 3))]
pub struct Contract {
    local_one: LocalState<u64>,
    global_one: GlobalState<Bytes>,
}

#[avm_sdk::contract]
impl Contract {
    #[avm_sdk::bare(create = "require")]
    pub fn create(&self) {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
