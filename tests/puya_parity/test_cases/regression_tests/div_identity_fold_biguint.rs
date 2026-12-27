#![no_std]

use avm_sdk::{UInt512, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn self_div(x: UInt512) -> UInt512 {
    x / x
}

#[approval]
pub fn approval() -> bool {
    assert(self_div(UInt512::from_u64(5)) == UInt512::from_u64(1));
    assert(self_div(UInt512::zero()) == UInt512::from_u64(1));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
