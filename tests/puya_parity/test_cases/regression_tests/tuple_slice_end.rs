#![no_std]

use puya_sdk::{approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let x = tx::num_app_args();
    let t = (x, x + 1, x + 2);
    // Slice t[1..3] keeps the last element (index 2 -> x + 2).
    let sliced = (t.1, t.2);
    assert(sliced.1 == x + 2);
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}
