#![no_std]

use puya_sdk::{approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn do_some_ops(
    a: u64,
    b: u64,
) -> (
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
) {
    let c = a + b;
    (
        c,
        c + 1,
        c + 2,
        c + 3,
        c + 4,
        c + 5,
        c + 6,
        c + 7,
        c + 8,
        c + 9,
        c + 10,
        c + 11,
        c + 12,
        c + 13,
    )
}

#[approval]
pub fn approval() -> bool {
    let (a, b, c, d, e, f, g, h, i, j, k, l, m, n) = do_some_ops(0, 0);
    assert(a == 0);
    assert(b == 1);
    assert(c == 2);
    assert(d == 3);
    assert(e == 4);
    assert(f == 5);
    assert(g == 6);
    assert(h == 7);
    assert(i == 8);
    assert(j == 9);
    assert(k == 10);
    assert(l == 11);
    assert(m == 12);
    assert(n == 13);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
