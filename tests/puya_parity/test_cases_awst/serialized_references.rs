#![no_std]

use avm_sdk::{String, arc4_struct, contract, log_val, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TextPair {
    pub first: String,
    pub second: String,
}

#[contract]
pub struct MyContract;

#[contract]
impl MyContract {
    #[method(abi = "method((string,string))void")]
    pub fn method(&self, arg: TextPair) {
        log_val(arg.first);
        log_val(arg.second);
    }
}
