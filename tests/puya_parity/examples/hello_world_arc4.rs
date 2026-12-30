#![no_std]

use puya_sdk::{AvmString, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct HelloWorldContract;

#[contract]
impl HelloWorldContract {
    #[method]
    pub fn hello(&self, name: AvmString) -> AvmString {
        AvmString::from_str("Hello, ") + name
    }
}
