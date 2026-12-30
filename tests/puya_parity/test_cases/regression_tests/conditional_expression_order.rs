#![no_std]

use puya_sdk::{approval, assert, clear, global};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let mut a = 0u64;
    let result = if {
        a = global::group_size();
        a != 0
    } {
        a
    } else {
        0
    };
    assert(result == global::group_size());
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
