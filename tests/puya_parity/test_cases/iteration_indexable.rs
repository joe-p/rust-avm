#![no_std]

use puya_sdk::{Bytes, approval, clear, log};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn log_with_index(idx: u64, value: Bytes) {
    let digits = Bytes::from_slice(b"0123456789");
    log(digits.extract(idx, 1) + Bytes::from_slice(b"=") + value);
}

fn test_forwards() {
    let s = Bytes::from_slice(b"abc");
    let mut i = 0u64;
    while i < s.len() {
        log(s.extract(i, 1));
        i += 1;
    }
}

fn test_reversed() {
    let s = Bytes::from_slice(b"abc");
    let mut i = s.len();
    while i > 0 {
        i -= 1;
        log(s.extract(i, 1));
    }
}

fn test_forwards_with_forwards_index() {
    let s = Bytes::from_slice(b"abc");
    let mut idx = 0u64;
    while idx < s.len() {
        log_with_index(idx, s.extract(idx, 1));
        idx += 1;
    }
}

fn test_forwards_with_reverse_index() {
    let s = Bytes::from_slice(b"abc");
    let len = s.len();
    let mut i = 0u64;
    while i < len {
        log_with_index(len - 1 - i, s.extract(i, 1));
        i += 1;
    }
}

fn test_reverse_with_forwards_index() {
    let s = Bytes::from_slice(b"abc");
    let len = s.len();
    let mut idx = 0u64;
    while idx < len {
        log_with_index(idx, s.extract(len - 1 - idx, 1));
        idx += 1;
    }
}

fn test_reverse_with_reverse_index() {
    let s = Bytes::from_slice(b"abc");
    let mut idx = s.len();
    while idx > 0 {
        idx -= 1;
        log_with_index(idx, s.extract(idx, 1));
    }
}

fn test_empty() {
    let empty = Bytes::empty();
    let mut i = 0u64;
    while i < empty.len() {
        log(empty.extract(i, 1));
        i += 1;
    }
}

fn test_break() {
    let s = Bytes::from_slice(b"abc");
    let mut i = 0u64;
    while i < s.len() {
        log(s.extract(i, 1));
        break;
    }
}

fn test_tuple_target() {
    let s = Bytes::from_slice(b"t");
    let mut idx = 0u64;
    while idx < s.len() {
        let tup = (idx, s.extract(idx, 1));
        log_with_index(tup.0, tup.1);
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
