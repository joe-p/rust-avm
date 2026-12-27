#![no_std]

use avm_sdk::{UInt512, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let res = UInt512::from_u64(3) / UInt512::zero();
    assert(res == UInt512::from_u64(1));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
