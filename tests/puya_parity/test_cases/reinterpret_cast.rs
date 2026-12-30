#![no_std]

use puya_sdk::{Bytes, BigUInt, assert, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct ReinterpretCastContract;

#[contract]
impl ReinterpretCastContract {
    #[method]
    pub fn bytes_to_bool(&self) -> bool {
        Bytes::empty().to_bool()
    }

    #[method]
    pub fn test_bytes_to_biguint(&self) {
        assert(BigUInt::from_bytes_unchecked(Bytes::empty()).to_bool());
    }
}
