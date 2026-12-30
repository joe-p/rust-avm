#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, log};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn expensive_op(val: u64) -> u64 {
    assert(val != 42);
    log(Bytes::from_slice(b"expensive_op"));
    val
}

fn side_effecting_op(val: u64) -> u64 {
    assert(val != 42);
    log(Bytes::from_slice(b"side_effecting_op"));
    val
}

#[approval]
pub fn approval() -> u64 {
    let a = 1u64;
    let b = 2u64;

    let c = if a != 0 { a } else { b };
    let d = if b != 0 { a } else { b };

    let e0 = expensive_op(0);
    let e = if e0 != 0 { e0 } else { side_effecting_op(1) };

    let f0 = expensive_op(3);
    let f = if f0 != 0 { f0 } else { side_effecting_op(42) };

    let g0 = side_effecting_op(0);
    let g = if g0 != 0 { expensive_op(42) } else { g0 };

    let h0 = side_effecting_op(2);
    let h = if h0 != 0 { expensive_op(3) } else { h0 };

    let i = if b < c { a } else { d + e };

    let result = a * b * c * d * f * h - e - g + i;
    log(Bytes::from_u64(result));
    result
}

#[clear]
pub fn clear() -> u64 {
    0
}
