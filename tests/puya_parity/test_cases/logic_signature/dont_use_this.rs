#![no_std]

use puya_sdk::{Bytes, assert, lsig, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::logicsig]
pub fn dont_use_this() -> bool {
    assert(lsig::arg(1) == Bytes::from_str("this is not secure"));
    assert(lsig::arg(0) == Bytes::from_str("0"));
    assert(lsig::arg(2) == Bytes::from_str("2"));
    assert(lsig::arg(3) == Bytes::from_str("3"));
    assert(lsig::arg(4) == Bytes::from_str("4"));
    assert(lsig::arg(tx::num_app_args()) == Bytes::from_str("cant_happen"));
    true
}
