#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, log};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn one_hundred(c: u64) -> u64 {
    let mut a = 25u64;
    let mut b = 2u64;
    if a < c {
        b = 1;
        a = 100;
    }
    b *= b;
    a * b
}

fn phi_in_equiv_class(y: u64, b: bool) -> u64 {
    let mut x = if b {
        let tmp1 = y;
        tmp1
    } else {
        let tmp2 = y;
        tmp2
    };
    x += 1;
    x
}

#[approval]
pub fn approval() -> u64 {
    let mut a = 1u64 + 2;
    let mut b = 4u64 * 5;

    a = a * b;
    b = a + b;

    while a < 5 {
        b = b + a;
        a = a + 1;
    }

    let mut i = 0u64;
    while i < 5 {
        b = b + a;
        a = a + i;
        i += 1;
    }

    let mut c = if a < b {
        if b < 2 {
            b = 3 + 2;
            a + b
        } else {
            b = 2 * a;
            if ((3 * 4) + 2) * b != 0 {
                2
            } else {
                return 3;
            }
        }
    } else if b == a {
        a * b
    } else {
        a - b
    };
    c = c + one_hundred(c);
    log(Bytes::from_u64(c));
    assert(phi_in_equiv_class(3, true) == 4);
    assert(phi_in_equiv_class(3, false) == 4);
    c
}

#[clear]
pub fn clear() -> u64 {
    one_hundred(40)
}
