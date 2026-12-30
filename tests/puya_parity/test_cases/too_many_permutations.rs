#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn four_args(a: Bytes, b: Bytes, c: Bytes, d: Bytes) -> bool {
    a.concat(b).concat(c).concat(d).len() > 0
}

fn two_args(a: Bytes, b: Bytes) {
    assert(a.concat(b).len() > 0);
}

#[approval]
pub fn approval() -> bool {
    let a = tx::app_arg(0);
    let b = tx::app_arg(1);
    let c = tx::app_arg(2);
    let d = tx::app_arg(3);

    assert(a != c || b != d);
    assert(four_args(a, b, c, d));
    two_args(a, b);
    two_args(c, d);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
