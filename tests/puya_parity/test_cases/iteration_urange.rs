#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, log};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn log_with_index(idx: u64, value: Bytes) {
    let digits = Bytes::from_slice(b"0123456789");
    log(digits.extract(idx, 1) + Bytes::from_slice(b"=") + value);
}

fn test_forwards() {
    let values = Bytes::from_slice(b" a b c");
    let mut i = 1u64;
    let mut last_i = 0u64;
    while i < 7 {
        log(values.extract(i, 1));
        last_i = i + 1;
        i += 2;
    }
    assert(last_i == 6);
}

fn test_reversed() {
    let values = Bytes::from_slice(b" a b c");
    let mut i = 5u64;
    let mut last_i;
    loop {
        log(values.extract(i, 1));
        last_i = i + 1;
        if i <= 1 {
            break;
        }
        i -= 2;
    }
    assert(last_i == 2);
}

fn test_forwards_with_forwards_index() {
    let values = Bytes::from_slice(b" a b c");
    let mut idx = 0u64;
    let mut i = 1u64;
    let mut last_i = 0u64;
    let mut last_idx = 0u64;
    while i < 7 {
        log_with_index(idx, values.extract(i, 1));
        last_i = i + 1;
        last_idx = idx + 1;
        i += 2;
        idx += 1;
    }
    assert(last_i == 6);
    assert(last_idx == 3);
}

fn test_forwards_with_reverse_index() {
    let values = Bytes::from_slice(b" a b c");
    let mut idx = 2u64;
    let mut i = 1u64;
    let mut last_i = 0u64;
    let mut last_idx = 0u64;
    while i < 7 {
        log_with_index(idx, values.extract(i, 1));
        last_i = i + 1;
        last_idx = idx + 1;
        i += 2;
        if idx > 0 {
            idx -= 1;
        }
    }
    assert(last_i == 6);
    assert(last_idx == 1);
}

fn test_reverse_with_forwards_index() {
    let values = Bytes::from_slice(b" a b c");
    let mut idx = 0u64;
    let mut i = 5u64;
    let mut last_i;
    let mut last_idx;
    loop {
        log_with_index(idx, values.extract(i, 1));
        last_i = i + 1;
        last_idx = idx + 1;
        idx += 1;
        if i <= 1 {
            break;
        }
        i -= 2;
    }
    assert(last_i == 2);
    assert(last_idx == 3);
}

fn test_reverse_with_reverse_index() {
    let values = Bytes::from_slice(b" a b c");
    let mut idx = 2u64;
    let mut i = 5u64;
    let mut last_i;
    let mut last_idx;
    loop {
        log_with_index(idx, values.extract(i, 1));
        last_i = i + 1;
        last_idx = idx + 1;
        if i <= 1 {
            break;
        }
        i -= 2;
        idx -= 1;
    }
    assert(last_i == 2);
    assert(last_idx == 1);
}

fn test_empty() {
    let mut i = 0u64;
    while i < 0 {
        log(Bytes::from_u64(i));
        i += 1;
    }
}

fn test_break() {
    let values = Bytes::from_slice(b" a b c");
    let mut i = 1u64;
    let mut last_i = 0u64;
    while i < 7 {
        log(values.extract(i, 1));
        last_i = i;
        break;
    }
    assert(last_i == 1);
}

fn test_tuple_target() {
    let values = Bytes::from_slice(b"t");
    let mut idx = 0u64;
    while idx < 1 {
        let tup = (idx, idx);
        log_with_index(tup.0, values.extract(tup.1, 1));
        idx += 1;
    }
}

#[approval]
pub fn approval() -> bool {
    log(Bytes::from_slice(b"test_forwards"));
    test_forwards();
    log(Bytes::from_slice(b"test_reversed"));
    test_reversed();
    log(Bytes::from_slice(b"test_forwards_with_forwards_index"));
    test_forwards_with_forwards_index();
    log(Bytes::from_slice(b"test_forwards_with_reverse_index"));
    test_forwards_with_reverse_index();
    log(Bytes::from_slice(b"test_reverse_with_forwards_index"));
    test_reverse_with_forwards_index();
    log(Bytes::from_slice(b"test_reverse_with_reverse_index"));
    test_reverse_with_reverse_index();
    log(Bytes::from_slice(b"test_empty"));
    test_empty();
    log(Bytes::from_slice(b"test_break"));
    test_break();
    log(Bytes::from_slice(b"test_tuple_target"));
    test_tuple_target();
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
