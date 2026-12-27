#![no_std]

use avm_sdk::{approval, assert, clear, ops, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    if tx::num_app_args() == 0 {
        assert(ops::shl(1, 64) == 0);
    } else {
        assert(ops::shr(1, 64) == 0);
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
