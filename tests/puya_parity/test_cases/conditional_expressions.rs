#![no_std]

use avm_sdk::{Bytes, approval, assert, clear, log, log_val, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn expensive_op(val: u64) -> u64 {
    assert(val != 42);
    log(Bytes::from_slice(b"expensive_op"));
    val
}

#[inline(never)]
fn side_effecting_op(val: u64) -> u64 {
    assert(val != 42);
    log(Bytes::from_slice(b"side_effecting_op"));
    val
}

#[approval]
pub fn approval() -> u64 {
    let a = 1u64;
    let b = 0u64;
    let c = if a != 0 { a } else { expensive_op(42) };
    let d = if b != 0 { side_effecting_op(42) } else { b };
    let e = if b != 0 { b } else { expensive_op(3) };
    let f = if a != 0 { side_effecting_op(4) } else { a };
    let g = if tx::num_app_args() != 0 {
        expensive_op(5)
    } else {
        expensive_op(6)
    };
    let h = if tx::num_app_args() != 0 {
        side_effecting_op(2)
    } else {
        side_effecting_op(5)
    };
    let res = c + d + e + f + g + h;
    log_val(res);
    res
}

#[clear]
pub fn clear() -> u64 {
    0
}
