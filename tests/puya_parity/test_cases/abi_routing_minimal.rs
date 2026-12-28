#![no_std]

use avm_sdk::{GlobalState, contract, init};

#[contract]
pub struct MinimumARC4 {
    pub gvalue: GlobalState<u64>,
}

#[contract]
impl MinimumARC4 {
    #[init]
    pub fn init(&mut self) {
        self.gvalue.set(4);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
