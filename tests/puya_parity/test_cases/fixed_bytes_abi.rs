#![no_std]

use puya_sdk::{Bytes, FixedBytes, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct FixedBytesABI;

#[contract]
impl FixedBytesABI {
    #[method]
    pub fn check_fixed(&self, val: FixedBytes<11>) -> FixedBytes<11> {
        val.validate();
        val
    }

    #[method]
    pub fn check_dynamic(&self, val: Bytes) -> FixedBytes<11> {
        FixedBytes::<11>::from_bytes(val)
    }

    #[method]
    pub fn to_dynamic(&self, val: FixedBytes<11>) -> Bytes {
        val.as_bytes()
    }
}
