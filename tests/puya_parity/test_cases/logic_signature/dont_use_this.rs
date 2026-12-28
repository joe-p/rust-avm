#![no_std]

use avm_sdk::{Bytes, lsig, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::logicsig]
pub fn dont_use_this() -> bool {
    avm_sdk::assert(lsig::arg(1) == Bytes::from_str("this is not secure"));
    avm_sdk::assert(lsig::arg(0) == Bytes::from_str("0"));
    avm_sdk::assert(lsig::arg(2) == Bytes::from_str("2"));
    avm_sdk::assert(lsig::arg(3) == Bytes::from_str("3"));
    avm_sdk::assert(lsig::arg(4) == Bytes::from_str("4"));
    avm_sdk::assert(lsig::arg(tx::num_app_args()) == Bytes::from_str("cant_happen"));
    true
}
