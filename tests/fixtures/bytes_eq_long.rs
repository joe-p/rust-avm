//! Regression fixture: `Bytes` equality/inequality must use polymorphic `==`/`!=`,
//! not BigUint numeric `b==`/`b!=`, so >64-byte operands compare exactly and trap-free.
#![no_std]

use avm_sdk::{Bytes, approval, tx};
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
    avm_sdk::assert(a != long);
    avm_sdk::assert(b == long);
    1
}
