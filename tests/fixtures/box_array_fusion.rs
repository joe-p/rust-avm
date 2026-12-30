#![no_std]

//! Focused fixture for box/array high-level IR fusion: whole-value box reads and
//! array mutations should be rewritten into in-place box_extract/box_replace/
//! box_resize/box_splice operations by Puya's aggregate box pass.

use puya_sdk::{Array, StateBox, arc4_struct, contract, method};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TupleWithArray {
    pub arr: Array<u64>,
    pub bar: u64,
}

#[contract]
pub struct BoxArrayFusion {
    #[state(key = "box")]
    box_: StateBox<Array<u64>>,
    #[state(key = "sbox")]
    struct_box_: StateBox<TupleWithArray>,
}

#[contract]
impl BoxArrayFusion {
    #[method]
    pub fn append(&self, value: u64) {
        let mut arr = self.box_.get();
        arr.push(value);
        self.box_.set(arr);
    }

    #[method]
    pub fn pop(&self) -> u64 {
        let mut arr = self.box_.get();
        let popped = arr.pop();
        self.box_.set(arr);
        popped
    }

    #[method]
    pub fn set_item(&self, idx: u64, value: u64) {
        let mut arr = self.box_.get();
        arr.set(idx, value);
        self.box_.set(arr);
    }

    #[method]
    pub fn struct_append(&self, value: u64) {
        let mut t = self.struct_box_.get();
        t.arr.push(value);
        self.struct_box_.set(t);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
