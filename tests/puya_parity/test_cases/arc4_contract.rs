#![no_std]

use puya_sdk::{contract, method};

#[contract]
pub struct TestContract;

#[contract]
impl TestContract {
    #[method]
    pub fn test_method(&self, value: u64) -> u64 {
        value + self.internal_method()
    }

    fn internal_method(&self) -> u64 {
        1
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
