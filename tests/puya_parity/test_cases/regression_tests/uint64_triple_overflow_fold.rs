#![no_std]

use puya_sdk::{approval, assert, clear, global};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    // Regression: `(x + 10^19) + 10^19` must not fold `10^19 + 10^19` (overflows u64).
    let x = global::group_size();
    assert(x + 10_000_000_000_000_000_000u64 + 10_000_000_000_000_000_000u64 > 0);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
