#![no_std]

use puya_sdk::{approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    // Non-bool logical fold: (5 != 0 && 3 != 0) == true (1), (5 != 0 || 3 != 0) == true (1).
    let a = 5u64;
    let b = 3u64;
    assert(((a != 0) && (b != 0)) as u64 == 1);
    assert(((a != 0) || (b != 0)) as u64 == 1);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
