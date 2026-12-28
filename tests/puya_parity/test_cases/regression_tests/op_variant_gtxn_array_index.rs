#![no_std]

use avm_sdk::{Bytes, approval, assert, clear, tx};

#[approval]
pub fn approval() -> u64 {
    assert(tx::group_app_arg(0, 256) != Bytes::empty());
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
