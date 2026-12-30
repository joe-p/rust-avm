#![no_std]

use puya_sdk::{Array, StateBox, assert};

pub type ArrayU64 = Array<u64>;

#[puya_sdk::contract]
pub struct ArrayUInt64 {
    #[state(key = "box")]
    box_: StateBox<ArrayU64>,
}

#[puya_sdk::contract]
impl ArrayUInt64 {
    #[puya_sdk::method]
    pub fn bootstrap(&self) {
        self.box_.set(ArrayU64::new());
    }

    #[puya_sdk::method]
    pub fn append(&self, value: u64) {
        self.box_.as_view().append(value);
    }

    #[puya_sdk::method]
    pub fn concat(&self, array: ArrayU64) {
        self.box_.as_view().extend(array);
    }

    #[puya_sdk::method]
    pub fn pop(&self) -> u64 {
        self.box_.as_view().pop()
    }

    #[puya_sdk::method]
    pub fn get(&self, idx: u64) -> u64 {
        self.box_.as_view().get_item(idx)
    }

    #[puya_sdk::method]
    pub fn set(&self, idx: u64, value: u64) {
        self.box_.as_view().set_item(idx, value);
    }

    #[puya_sdk::method]
    pub fn verify(&self, expected: ArrayU64) {
        let view = self.box_.as_view();
        let n = expected.len();
        assert(view.len() == n);
        let mut i = 0u64;
        while i < n {
            assert(view.get_item(i) == expected.get(i));
            i += 1;
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
