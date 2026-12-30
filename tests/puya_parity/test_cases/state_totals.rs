#![no_std]

use puya_sdk::{Bytes, GlobalState, LocalState};

#[puya_sdk::contract(state_totals(local_bytes = 1, global_uints = 3))]
pub struct Contract {
    local_one: LocalState<u64>,
    global_one: GlobalState<Bytes>,
}

#[puya_sdk::contract]
impl Contract {
    #[puya_sdk::bare(create = "require")]
    pub fn create(&self) {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
