#![no_std]

use puya_sdk::{String, approval, assert, clear, log_val};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    test_tuple_cmp_eval();
    test_tuple_cmp_empty();
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

fn test_tuple_cmp_eval() {
    // Different-length tuples evaluate all operands, then compare unequal.
    let a = (String::from_str("abc"), log_and_return(42));
    let b = (String::from_str("abc"),);
    let _ = (a, b);

    let a2 = (String::from_str("abc"), log_and_return(43));
    let b2 = (String::from_str("abc"),);
    let _ = (a2, b2);

    let a3 = (String::from_str("abc"),);
    let b3 = (String::from_str("abc"), log_and_return(44));
    let _ = (a3, b3);

    let a4 = (String::from_str("abc"),);
    let b4 = (String::from_str("abc"), log_and_return(45));
    let _ = (a4, b4);

    // Same-length tuples: operands evaluated before comparison, lexicographical `!=`/`==`.
    let r1 = (1u64, 2u64) != (3u64, log_and_return(46));
    assert(r1);
    let r2 = (1u64, 2u64) == (3u64, log_and_return(47));
    assert(!r2);

    // Also exercise lexicographical `<` / `<=` / `>` / `>=` on tuples.
    assert((1u64, 2u64) < (1u64, 3u64));
    assert((1u64, 5u64) < (2u64, 0u64));
    assert((2u64, 1u64) >= (2u64, 1u64));
}

fn test_tuple_cmp_empty() {
    assert(() == ());
    let tmp = () != ();
    assert(!tmp);
}

fn log_and_return(val: u64) -> u64 {
    log_val(val);
    val
}
