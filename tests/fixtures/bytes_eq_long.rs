//! Regression fixture: `Bytes` equality/inequality must use polymorphic `==`/`!=`,
//! not BigUint numeric `b==`/`b!=`, so >64-byte operands compare exactly and trap-free.
#![no_std]

use puya_sdk::{Bytes, approval, assert, tx};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let a = tx::app_arg(0);
    let b = tx::app_arg(1);
    let long = Bytes::from_slice(&[0xABu8; 72]);
    assert(a != long);
    assert(b == long);
    1
}
