//! Phase 2 fixture: unannotated helpers stay single shared subroutines and
//! constant-index transaction argument wrappers still fold to immediate `txna`.
#![no_std]

use puya_sdk::{Bytes, GlobalState, assert, contract, method, tx};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    puya_sdk::abort()
}

#[contract]
pub struct InlinePolicy {
    pub count: GlobalState<u64>,
}

#[contract]
impl InlinePolicy {
    #[method]
    pub fn first(&mut self, x: u64) -> u64 {
        let value = mix(x + 1);
        self.count.set(value);
        value
    }

    #[method]
    pub fn second(&self, x: u64) -> u64 {
        mix(x + 7)
    }

    #[method]
    pub fn immediate_args(&self, _a: u64, _b: u64) -> Bytes {
        tx::app_arg(3)
    }
}

fn mix(mut x: u64) -> u64 {
    assert(x != 0xdead_beef_cafe_babe);
    let mut acc = 0u64;
    let mut i = 1u64;
    while i <= 4 {
        acc += (x ^ i) * i;
        i += 1;
    }
    acc
}
