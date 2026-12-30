#![no_std]

use puya_sdk::{Array, FixedBytes, StateBox, assert};

pub type ArrayU64 = Array<u64>;
pub type Bytes4096 = FixedBytes<4096>;
pub type LargeBytes = Array<Bytes4096>;

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructWithArrayU64 {
    pub a: u64,
    pub arr: ArrayU64,
    pub b: u64,
    pub padding: LargeBytes,
}

#[puya_sdk::contract]
pub struct StructArrayUInt64 {
    #[state(key = "box")]
    box_: StateBox<StructWithArrayU64>,
}

#[puya_sdk::contract]
impl StructArrayUInt64 {
    #[puya_sdk::method]
    pub fn bootstrap(&self) {
        self.box_.set(StructWithArrayU64 {
            a: 1,
            arr: ArrayU64::new(),
            b: 2,
            padding: LargeBytes::new(),
        });
        self.box_.field_padding().append(Bytes4096::zero());
        self.verify(ArrayU64::new());
    }

    #[puya_sdk::method]
    pub fn append(&self, value: u64) {
        self.box_.field_arr().append(value);
    }

    #[puya_sdk::method]
    pub fn concat(&self, array: ArrayU64) {
        self.box_.field_arr().extend(array);
    }

    #[puya_sdk::method]
    pub fn pop(&self) -> u64 {
        self.box_.field_arr().pop()
    }

    #[puya_sdk::method]
    pub fn get(&self, idx: u64) -> u64 {
        self.box_.field_arr().get_item(idx)
    }

    #[puya_sdk::method]
    pub fn set(&self, idx: u64, value: u64) {
        self.box_.field_arr().set_item(idx, value);
    }

    #[puya_sdk::method]
    pub fn verify(&self, expected: ArrayU64) {
        assert(self.box_.field_arr().read_all() == expected);
        assert(self.box_.field_a().get() == 1);
        assert(self.box_.field_b().get() == 2);
        assert(self.box_.field_padding().len() == 1);
        assert(self.box_.length_checked() > 4096);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
