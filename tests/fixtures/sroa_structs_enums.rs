//! Phase 3 fixture: SROA for local structs, nested structs, multi-return subroutines,
//! and tagged enum (`Option<u64>`) pattern matching.
#![no_std]

use puya_macros::approval;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[derive(Copy, Clone)]
struct Point {
    x: u64,
    y: u64,
}

#[derive(Copy, Clone)]
struct Rect {
    origin: Point,
    w: u64,
    h: u64,
}

#[inline(never)]
fn make_rect(x: u64, y: u64, w: u64, h: u64) -> Rect {
    Rect {
        origin: Point { x, y },
        w,
        h,
    }
}

#[inline(never)]
fn checked_area(r: Rect) -> Option<u64> {
    if r.w == 0 || r.h == 0 {
        None
    } else {
        Some(r.w * r.h + r.origin.x + r.origin.y)
    }
}

#[approval]
pub fn approval() -> u64 {
    let r = make_rect(3, 4, 10, 20);
    match checked_area(r) {
        Some(v) => v,
        None => 0,
    }
}
