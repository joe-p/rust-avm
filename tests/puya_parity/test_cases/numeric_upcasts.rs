#![no_std]

use avm_sdk::{UInt512, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let b = false;
    let u = 3u64;
    let big = UInt512::from_u64(5);

    // bool -> u64 -> UInt512 upcasts across multiplication matrix
    assert((b as u64) * 2 == 0);
    assert((b as u64) * u == 0);
    assert(UInt512::from_bool(b) * big == UInt512::zero());
    assert(2u64 * u == 6);
    assert(UInt512::from_u64(2) * big == UInt512::from_u64(10));
    assert(UInt512::from_u64(u) * big == UInt512::from_u64(15));
    assert(big * UInt512::from_u64(u) == UInt512::from_u64(15));
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
