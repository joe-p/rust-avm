#![no_std]

use puya_sdk::{Bytes, abort, approval, assert, clear, log, log_val, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

const ADD: u64 = 1;
const SUB: u64 = 2;
const MUL: u64 = 3;
const DIV: u64 = 4;

#[inline(never)]
fn itoa(i: u64) -> Bytes {
    let digits = Bytes::from_slice(b"0123456789");
    let radix = digits.len();
    if i < radix {
        return digits.extract(i, 1);
    }
    itoa(i / radix) + digits.extract(i % radix, 1)
}

#[inline(never)]
fn op_str(action: u64) -> Bytes {
    match action {
        ADD => Bytes::from_slice(b" + "),
        SUB => Bytes::from_slice(b" - "),
        MUL => Bytes::from_slice(b" * "),
        DIV => Bytes::from_slice(b" // "),
        _ => Bytes::from_slice(b" - "),
    }
}

#[inline(never)]
fn do_calc(action: u64, a: u64, b: u64) -> u64 {
    match action {
        ADD => a + b,
        SUB => a - b,
        MUL => a * b,
        DIV => a / b,
        _ => abort(),
    }
}

#[approval]
pub fn approval() -> u64 {
    let num_args = tx::num_app_args();
    let (action, a, b) = if num_args == 0 {
        log_val(0u64);
        log_val(0u64);
        (0u64, 0u64, 0u64)
    } else {
        assert(num_args == 3);
        let action = tx::app_arg(0).as_u64();
        let a_bytes = tx::app_arg(1);
        let b_bytes = tx::app_arg(2);
        log(a_bytes);
        log(b_bytes);
        (action, a_bytes.as_u64(), b_bytes.as_u64())
    };

    let result = do_calc(action, a, b);
    let result_b =
        itoa(a) + op_str(action) + itoa(b) + Bytes::from_slice(b" = ") + itoa(result);
    log(result_b);
    1
}

#[clear]
pub fn clear() -> bool {
    true
}
