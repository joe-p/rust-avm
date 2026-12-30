#![no_std]

use puya_sdk::{abort, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct NeverReturns;

#[contract]
impl NeverReturns {
    #[method]
    pub fn err(&self) -> ! {
        abort()
    }
}
