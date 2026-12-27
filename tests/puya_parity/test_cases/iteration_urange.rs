#![no_std]

use avm_sdk::{Bytes, approval, assert, clear, log, log_val};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    // Stepped range urange(1, 7, 2) -> 1, 3, 5
    log(Bytes::from_slice(b"test_forwards"));
    let mut v = 1u64;
    let mut last = 0u64;
    while v < 7 {
        let mut body_v = v;
        log_val(body_v);
        body_v += 100;
        last = body_v;
        v += 2;
    }
    assert(last == 105);

    log(Bytes::from_slice(b"test_reversed"));
    let mut r = 5u64;
    loop {
        log_val(r);
        if r <= 1 {
            break;
        }
        r -= 2;
    }

    log(Bytes::from_slice(b"test_break"));
    let mut k = 1u64;
    while k < 7 {
        if k == 3 {
            break;
        }
        log_val(k);
        k += 2;
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
