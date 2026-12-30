#![no_std]

use puya_sdk::{global, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct AppCall;

#[puya_macros::contract]
impl AppCall {
    #[puya_macros::method]
    pub fn some_value(&self) -> u64 {
        global::group_size() * (tx::group_index() + 1)
    }
}
