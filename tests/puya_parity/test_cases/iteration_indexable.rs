#![no_std]

use avm_sdk::{Bytes, approval, clear, log};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn digit(n: u64) -> Bytes {
    Bytes::from_u64(n + 48).extract(7, 1)
}

#[approval]
pub fn approval() -> bool {
    let data = Bytes::from_slice(b"abc");
    let len = data.len();

    log(Bytes::from_slice(b"test_forwards"));
    let mut i = 0u64;
    while i < len {
        log(data.extract(i, 1));
        i += 1;
    }

    log(Bytes::from_slice(b"test_reversed"));
    let mut r = len;
    while r > 0 {
        r -= 1;
        log(data.extract(r, 1));
    }

    log(Bytes::from_slice(b"test_forwards_with_forwards_index"));
    let mut i = 0u64;
    while i < len {
        log(digit(i) + Bytes::from_slice(b"=") + data.extract(i, 1));
        i += 1;
    }

    log(Bytes::from_slice(b"test_break"));
    let mut i = 0u64;
    while i < len {
        if i == 1 {
            break;
        }
        log(data.extract(i, 1));
        i += 1;
    }

    let empty = Bytes::empty();
    let mut j = 0u64;
    while j < empty.len() {
        log(empty.extract(j, 1));
        j += 1;
    }
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
