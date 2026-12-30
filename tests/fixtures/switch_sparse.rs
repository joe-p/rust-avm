#![no_std]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn sparse_match(code: u64) -> u64 {
    match code {
        10 => 1,
        1000 => 2,
        99999 => 3,
        _ => 0,
    }
}

#[inline(never)]
fn match_one_only(x: u64) -> u64 {
    match x {
        1 => 42,
        _ => 7,
    }
}

#[puya_macros::approval]
pub fn approval() -> u64 {
    sparse_match(1000) + match_one_only(2)
}
