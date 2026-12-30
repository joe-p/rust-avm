//! Phase 3 fixture: copy-in / copy-out `&mut` lowering for `&mut self` methods,
//! chained `&mut` reborrows, and `&mut` to a field of a `#[packed]` struct.
#![no_std]

use puya_sdk::{approval, packed};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

struct Accumulator {
    total: u64,
    steps: u64,
}

impl Accumulator {
    #[inline(never)]
    fn add_one(&mut self, delta: u64) {
        self.total += delta;
        self.steps += 1;
    }

    #[inline(never)]
    fn add_twice(&mut self, delta: u64) -> u64 {
        self.add_one(delta);
        self.add_one(delta);
        self.total
    }
}

#[packed]
#[derive(Copy, Clone)]
pub struct Pair {
    pub a: u64,
    pub b: u64,
}

#[inline(never)]
fn bump(x: &mut u64, inc: u64) {
    *x += inc;
}

#[approval]
pub fn approval() -> u64 {
    let mut acc = Accumulator { total: 10, steps: 0 };
    let t = acc.add_twice(5);

    let mut pair = Pair { a: 100, b: 200 };
    bump(&mut pair.a, t + acc.steps);

    pair.a + pair.b
}
