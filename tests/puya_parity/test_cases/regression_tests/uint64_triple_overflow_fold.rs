#![no_std]

use avm_sdk::{approval, assert, clear, global, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    let x = global::group_size();
    if tx::num_app_args() == 0 {
        // Must NOT reassociate `(10^19 + 10^19)` into a wrapping fold.
        let y = (x + 10_000_000_000_000_000_000) + 10_000_000_000_000_000_000;
        assert(y > 0);
    } else {
        // Must NOT reassociate `(2^33 * 2^33)` into a wrapping fold.
        let y = (x * (1u64 << 33)) * (1u64 << 33);
        assert(y > 0);
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
