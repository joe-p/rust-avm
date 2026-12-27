#![no_std]

use avm_sdk::{approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

mod subs {
    #[inline(never)]
    pub fn zero() -> u64 {
        0
    }
}

mod pkg_a {
    pub type MyUInt64 = u64;

    pub mod pkg_1 {
        pub mod subs {
            #[inline(never)]
            pub fn one() -> u64 {
                1
            }
        }
    }
}

#[approval]
pub fn approval() -> u64 {
    let a = 1u64 + 2;
    let mut b = 4u64 * 5;
    if a == (1 + 2) * (4 - 3) {
        if b < 2 {
            b = 3 + 2;
            a + b
        } else {
            b = 2 * a;
            if ((3 * 4) + 2) * b != 0 { 2 } else { 3 }
        }
    } else {
        let x: pkg_a::MyUInt64 = 4;
        x
    }
}

#[clear]
pub fn clear() -> u64 {
    assert(tx::num_app_args() == 0);
    subs::zero() * pkg_a::pkg_1::subs::one()
}
