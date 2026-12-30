#![no_std]

use puya_sdk::{abort, contract, log_many, method, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(always)]
fn helper_fstack() -> u64 {
    let mut x = 0u64;
    let mut one = 1u64;
    if tx::num_app_args() > 0 {
        let mut i = 0u64;
        while i < 5 {
            x += one;
            one += 1;
            i += 1;
        }
    }
    log_many!("you won't see this", x, one);
    abort()
}

#[contract]
pub struct NeverReturnsFStack;

#[contract]
impl NeverReturnsFStack {
    #[method]
    pub fn method(&self) -> u64 {
        helper_fstack()
    }
}
