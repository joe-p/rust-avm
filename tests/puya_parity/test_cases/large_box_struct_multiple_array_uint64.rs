#![no_std]

use avm_sdk::{Array, FixedBytes, StateBox};

pub type ArrayU64 = Array<u64>;
pub type Bytes4096 = FixedBytes<4096>;
pub type LargeBytes = Array<Bytes4096>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructWithMultipleArrays {
    pub a: u64,
    pub arr1: ArrayU64,
    pub arr2: ArrayU64,
    pub arr3: ArrayU64,
    pub b: u64,
    pub padding: LargeBytes,
}

fn inc_array(mut new: ArrayU64, inc: u64) -> ArrayU64 {
    let n = new.len();
    let mut idx = 0u64;
    while idx < n {
        new.set(idx, new.get(idx) + inc);
        idx += 1;
    }
    new
}

#[avm_sdk::contract]
pub struct StructMultipleArrayUInt64 {
    #[state(key = "box")]
    box_: StateBox<StructWithMultipleArrays>,
}

#[avm_sdk::contract]
impl StructMultipleArrayUInt64 {
    #[avm_sdk::method]
    pub fn bootstrap(&self) {
        self.box_.set(StructWithMultipleArrays {
            a: 1,
            arr1: ArrayU64::new(),
            arr2: ArrayU64::new(),
            arr3: ArrayU64::new(),
            b: 2,
            padding: LargeBytes::new(),
        });
        self.box_.field_padding().append(Bytes4096::zero());
        self.verify(ArrayU64::new());
    }

    #[avm_sdk::method]
    pub fn append(&self, value: u64) {
        self.box_.field_arr1().append(value);
        self.box_.field_arr2().append(value + 1);
        self.box_.field_arr3().append(value + 2);
    }

    #[avm_sdk::method(abi = "concat(uint64[])void")]
    pub fn concat(&self, array: ArrayU64) {
        self.box_.field_arr1().extend(array);
        self.box_.field_arr2().extend(inc_array(array, 1));
        self.box_.field_arr3().extend(inc_array(array, 2));
    }

    #[avm_sdk::method]
    pub fn pop(&self) -> u64 {
        let result = self.box_.field_arr1().pop();
        avm_sdk::assert(self.box_.field_arr2().pop() == result + 1);
        avm_sdk::assert(self.box_.field_arr3().pop() == result + 2);
        result
    }

    #[avm_sdk::method]
    pub fn get(&self, idx: u64) -> u64 {
        let result = self.box_.field_arr1().get_item(idx);
        avm_sdk::assert(self.box_.field_arr2().get_item(idx) == result + 1);
        avm_sdk::assert(self.box_.field_arr3().get_item(idx) == result + 2);
        result
    }

    #[avm_sdk::method]
    pub fn set(&self, idx: u64, value: u64) {
        self.box_.field_arr1().set_item(idx, value);
        self.box_.field_arr2().set_item(idx, value + 1);
        self.box_.field_arr3().set_item(idx, value + 2);
    }

    #[avm_sdk::method(abi = "verify(uint64[])void")]
    pub fn verify(&self, expected: ArrayU64) {
        avm_sdk::ensure_budget(2000);
        avm_sdk::assert(self.box_.field_arr1().read_all() == expected);
        avm_sdk::assert(self.box_.field_arr2().read_all() == inc_array(expected, 1));
        avm_sdk::assert(self.box_.field_arr3().read_all() == inc_array(expected, 2));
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
