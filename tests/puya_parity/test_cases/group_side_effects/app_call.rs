#![no_std]

use avm_sdk::{global, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct AppCall;

#[avm_macros::contract]
impl AppCall {
    #[avm_macros::method]
    pub fn some_value(&self) -> u64 {
        global::group_size() * (tx::group_index() + 1)
    }
}
