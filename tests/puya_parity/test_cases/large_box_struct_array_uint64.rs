#![no_std]

use avm_sdk::{Array, FixedBytes, StateBox};

pub type ArrayU64 = Array<u64>;
pub type Bytes4096 = FixedBytes<4096>;
pub type LargeBytes = Array<Bytes4096>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructWithArrayU64 {
    pub a: u64,
    pub arr: ArrayU64,
    pub b: u64,
    pub padding: LargeBytes,
}

#[avm_sdk::contract]
pub struct StructArrayUInt64 {
    #[state(key = "box")]
    box_: StateBox<StructWithArrayU64>,
}

#[avm_sdk::contract]
impl StructArrayUInt64 {
    #[avm_sdk::method]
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

    #[avm_sdk::method]
    pub fn append(&self, value: u64) {
        self.box_.field_arr().append(value);
    }

    #[avm_sdk::method(abi = "concat(uint64[])void")]
    pub fn concat(&self, array: ArrayU64) {
        self.box_.field_arr().extend(array);
    }

    #[avm_sdk::method]
    pub fn pop(&self) -> u64 {
        self.box_.field_arr().pop()
    }

    #[avm_sdk::method]
    pub fn get(&self, idx: u64) -> u64 {
        self.box_.field_arr().get_item(idx)
    }

    #[avm_sdk::method]
    pub fn set(&self, idx: u64, value: u64) {
        self.box_.field_arr().set_item(idx, value);
    }

    #[avm_sdk::method(abi = "verify(uint64[])void")]
    pub fn verify(&self, expected: ArrayU64) {
        avm_sdk::assert(self.box_.field_arr().read_all() == expected);
        avm_sdk::assert(self.box_.field_a().get() == 1);
        avm_sdk::assert(self.box_.field_b().get() == 2);
        avm_sdk::assert(self.box_.field_padding().len() == 1);
        avm_sdk::assert(self.box_.length_checked() > 4096);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
