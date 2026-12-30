#![no_std]

use puya_sdk::{Bytes, approval, assert, clear, log};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(never)]
fn test_self_ref_phi() -> u64 {
    let mut a = 1u64;
    while a < 100 {
        if a % 105 == 0 {
            continue;
        }
        if a % 21 == 0 {
            break;
        }
        a += 1;
    }
    a
}

#[inline(never)]
fn test_swap(mut i: u64) -> u64 {
    let mut x = 1u64;
    let mut y = 2u64;
    while i > 0 {
        let tmp = x;
        x = y;
        y = tmp;
        i -= 1;
    }
    x
}

#[inline(never)]
fn test_swap_loop(mut i: u64, mut j: u64) -> u64 {
    let mut x = 1u64;
    let mut y = 2u64;
    while i > 0 {
        while j > 0 {
            let tmp = x;
            x = y;
            y = tmp;
            j -= 1;
        }
        i -= 1;
    }
    x
}

#[inline(never)]
fn test_tuple_swap(mut a: u64, mut b: u64, i: u64) -> (u64, u64) {
    let mut idx = 0u64;
    while idx < i {
        let next = (b, a);
        a = next.0;
        b = next.1;
        idx += 1;
    }
    (a, b)
}

#[inline(never)]
fn test_param_update_with_reentrant_entry_block(mut x: u64) -> u64 {
    loop {
        x += 1;
        if x >= 10 {
            break;
        }
    }
    x
}

#[inline(never)]
fn test_param_update_with_reentrant_entry_block_v2(mut x: u64) -> u64 {
    x += 1;
    loop {
        if x >= 1 {
            break;
        }
    }
    x
}

#[inline(never)]
fn test_param_update_with_reentrant_entry_block_v3() {
    loop {
        if one() != 0 {
            break;
        }
    }
}

#[inline(never)]
fn one() -> u64 {
    1
}

#[inline(never)]
fn swap_args(a: u64, b: u64) -> (u64, u64) {
    (b, a)
}

#[inline(never)]
fn test_swap_args() {
    let a = one() + 123;
    let b = one() + 234;
    let (a, b) = swap_args(a, b);
    assert(a == 235);
    assert(b == 124);
}

#[approval]
pub fn approval() -> bool {
    let _ = test_self_ref_phi();
    let result1 = test_swap(1);
    log(Bytes::from_u64(result1));
    assert(result1 >= 1 && result1 <= 2);
    let result2 = test_swap(2);
    log(Bytes::from_u64(result2));
    assert(result2 >= 1 && result2 <= 2);
    let _ = test_swap_loop(7, 11);
    assert(test_param_update_with_reentrant_entry_block(0) == 10);
    let _ = test_param_update_with_reentrant_entry_block_v2(0);
    test_param_update_with_reentrant_entry_block_v3();
    test_swap_args();

    let (a, b) = test_tuple_swap(100, 200, 0);
    assert(a == 100);
    assert(b == 200);
    let (a, b) = test_tuple_swap(100, 200, 1);
    assert(a == 200);
    assert(b == 100);

    true
}

#[clear]
pub fn clear() -> bool {
    true
}
