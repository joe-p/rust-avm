#![no_std]

use puya_sdk::{Bytes, BigUInt, approval, clear, log_many, log_val, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> bool {
    log_val(0u64);
    log_val(b"1");
    log_val("2");
    log_val(tx::num_app_args() + 3);
    log_val(if tx::num_app_args() != 0 {
        Bytes::from_slice(b"4")
    } else {
        Bytes::empty()
    });
    log_many!(
        b"5",
        6u64,
        tx::num_app_args() + 7,
        BigUInt::from_u64(8),
        if tx::num_app_args() != 0 {
            Bytes::from_slice(b"9")
        } else {
            Bytes::empty()
        },
    );
    log_many!(
        sep = b"_";
        b"5",
        6u64,
        tx::num_app_args() + 7,
        BigUInt::from_u64(8),
        if tx::num_app_args() != 0 {
            Bytes::from_slice(b"9")
        } else {
            Bytes::empty()
        },
    );
    log_many!(
        sep = "_";
        b"5",
        6u64,
        tx::num_app_args() + 7,
        BigUInt::from_u64(8),
        if tx::num_app_args() != 0 {
            Bytes::from_slice(b"9")
        } else {
            Bytes::empty()
        },
    );
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
