#![no_std]

use avm_sdk::{approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn with_variable_condition(condition: bool) {
    let x = if condition { 1u64 } else { 0u64 };
    assert(x < 2);
    if condition {
        assert(x != 0);
    } else {
        assert(x == 0);
    }
    let y = if condition { 10u64 } else { 20u64 } + 5;
    assert(y == if condition { 15 } else { 25 });
}

#[approval]
pub fn approval() -> bool {
    with_variable_condition(false);
    with_variable_condition(true);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
