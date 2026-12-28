#![no_std]

use avm_sdk::{Array, StateBox};

pub type ArrayU64 = Array<u64>;

#[avm_sdk::contract]
pub struct ArrayUInt64 {
    #[state(key = "box")]
    box_: StateBox<ArrayU64>,
}

#[avm_sdk::contract]
impl ArrayUInt64 {
    #[avm_sdk::method]
    pub fn bootstrap(&self) {
        self.box_.set(ArrayU64::new());
    }

    #[avm_sdk::method]
    pub fn append(&self, value: u64) {
        self.box_.as_view().append(value);
    }

    #[avm_sdk::method(abi = "concat(uint64[])void")]
    pub fn concat(&self, array: ArrayU64) {
        self.box_.as_view().extend(array);
    }

    #[avm_sdk::method]
    pub fn pop(&self) -> u64 {
        self.box_.as_view().pop()
    }

    #[avm_sdk::method]
    pub fn get(&self, idx: u64) -> u64 {
        self.box_.as_view().get_item(idx)
    }

    #[avm_sdk::method]
    pub fn set(&self, idx: u64, value: u64) {
        self.box_.as_view().set_item(idx, value);
    }

    #[avm_sdk::method(abi = "verify(uint64[])void")]
    pub fn verify(&self, expected: ArrayU64) {
        let view = self.box_.as_view();
        let n = expected.len();
        avm_sdk::assert(view.len() == n);
        let mut i = 0u64;
        while i < n {
            avm_sdk::assert(view.get_item(i) == expected.get(i));
            i += 1;
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
