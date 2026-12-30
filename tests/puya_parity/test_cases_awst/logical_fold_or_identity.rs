#![no_std]

use puya_sdk::{approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[approval]
pub fn approval() -> bool {
    let x = tx::app_arg(0).as_u64();
    // 0 || x normalizes x to bool (0 or 1), must NOT fold to raw x!
    assert(((0u64 != 0) || (x != 0)) as u64 == 1);
    assert(((x != 0) || (0u64 != 0)) as u64 == 1);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
