#![no_std]

use avm_sdk::{Bytes, approval, clear, log};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn log_item(idx: u64, item: Bytes) {
    let d = Bytes::from_u64(idx + 48).extract(7, 1);
    log(d + Bytes::from_slice(b"=") + item);
}

#[approval]
pub fn approval() -> bool {
    let tup = (
        Bytes::from_slice(b"a"),
        Bytes::from_slice(b"b"),
        Bytes::from_slice(b"c"),
    );

    log(Bytes::from_slice(b"test_forwards"));
    log(tup.0);
    log(tup.1);
    log(tup.2);

    log(Bytes::from_slice(b"test_reversed"));
    log(tup.2);
    log(tup.1);
    log(tup.0);

    log(Bytes::from_slice(b"test_forwards_with_forwards_index"));
    log_item(0, tup.0);
    log_item(1, tup.1);
    log_item(2, tup.2);

    log(Bytes::from_slice(b"test_reverse_with_reverse_index"));
    log_item(2, tup.2);
    log_item(1, tup.1);
    log_item(0, tup.0);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
