#![no_std]

use puya_sdk::{abort, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(always)]
fn helper_always_aborts() -> u64 {
    abort()
}

#[contract]
pub struct NeverReturnsInlining;

#[contract]
impl NeverReturnsInlining {
    #[method]
    pub fn method(&self) -> u64 {
        helper_always_aborts()
    }
}
