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
    let items = (
        Bytes::from_slice(b"a"),
        Bytes::from_slice(b"b"),
        Bytes::from_slice(b"c"),
    );
    log(items.0);
    log(items.1);
    log(items.2);
}

fn test_reversed() {
    let items = (
        Bytes::from_slice(b"a"),
        Bytes::from_slice(b"b"),
        Bytes::from_slice(b"c"),
    );
    log(items.2);
    log(items.1);
    log(items.0);
}

fn test_forwards_with_forwards_index() {
    let items = (
        Bytes::from_slice(b"a"),
        Bytes::from_slice(b"b"),
        Bytes::from_slice(b"c"),
    );
    log_with_index(0, items.0);
    log_with_index(1, items.1);
    log_with_index(2, items.2);
}

fn test_forwards_with_reverse_index() {
    let items = (
        Bytes::from_slice(b"a"),
        Bytes::from_slice(b"b"),
        Bytes::from_slice(b"c"),
    );
    log_with_index(2, items.0);
    log_with_index(1, items.1);
    log_with_index(0, items.2);
}

fn test_reverse_with_forwards_index() {
    let items = (
        Bytes::from_slice(b"a"),
        Bytes::from_slice(b"b"),
        Bytes::from_slice(b"c"),
    );
    log_with_index(0, items.2);
    log_with_index(1, items.1);
    log_with_index(2, items.0);
}

fn test_reverse_with_reverse_index() {
    let items = (
        Bytes::from_slice(b"a"),
        Bytes::from_slice(b"b"),
        Bytes::from_slice(b"c"),
    );
    log_with_index(2, items.2);
    log_with_index(1, items.1);
    log_with_index(0, items.0);
}

fn test_break() {
    let items = (
        Bytes::from_slice(b"a"),
        Bytes::from_slice(b"b"),
        Bytes::from_slice(b"c"),
    );
    log(items.0);
}

fn test_tuple_target() {
    let tup = (0u64, Bytes::from_slice(b"t"));
    log_with_index(tup.0, tup.1);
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
