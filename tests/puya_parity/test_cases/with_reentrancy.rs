#![no_std]

use puya_sdk::{Bytes, approval, clear, log, log_val};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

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
fn fibonacci(n: u64) -> u64 {
    if n <= 1 {
        return n;
    }
    fibonacci(n - 1) + fibonacci(n - 2)
}

#[inline(never)]
fn silly(n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    let res = silly2(n + 2) - 2;
    log(Bytes::from_slice(b"silly = ") + itoa(res));
    res
}

#[inline(never)]
fn silly2(n: u64) -> u64 {
    let res = silly3(n);
    log(Bytes::from_slice(b"silly2 = ") + itoa(res));
    res
}

#[inline(never)]
fn silly3(n: u64) -> u64 {
    let res = if n > 5 { silly(n - 3) + 3 } else { n };
    log(Bytes::from_slice(b"silly3 = ") + itoa(res));
    res
}

#[approval]
pub fn approval() -> bool {
    log_val(fibonacci(5));
    let _ = silly(6);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
