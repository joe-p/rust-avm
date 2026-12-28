#![no_std]

use avm_sdk::{Array, FixedBytes, StateBox};

pub type ArrayBool = Array<bool>;
pub type Bytes4096 = FixedBytes<4096>;
pub type LargeBytes = Array<Bytes4096>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructWithArrayBool {
    pub padding: LargeBytes,
    pub a: bool,
    pub arr: ArrayBool,
    pub b: bool,
    pub trailing: Array<u64>,
}

#[avm_sdk::contract]
pub struct StructArrayBoolContract {
    #[state(key = "box")]
    box_: StateBox<StructWithArrayBool>,
}

#[avm_sdk::contract]
impl StructArrayBoolContract {
    #[avm_sdk::method]
    pub fn bootstrap(&self) {
        let mut trailing = Array::new();
        trailing.push(42u64);
        self.box_.set(StructWithArrayBool {
            padding: LargeBytes::new(),
            a: false,
            arr: ArrayBool::new(),
            b: true,
            trailing,
        });
        self.box_.field_padding().append(Bytes4096::zero());
        self.verify(ArrayBool::new());
    }

    #[avm_sdk::method]
    pub fn append(&self, value: bool) {
        self.box_.field_arr().append(value);
    }

    #[avm_sdk::method(abi = "concat(bool[])void")]
    pub fn concat(&self, array: ArrayBool) {
        self.box_.field_arr().extend(array);
    }

    #[avm_sdk::method]
    pub fn pop(&self) -> bool {
        self.box_.field_arr().pop()
    }

    #[avm_sdk::method]
    pub fn get(&self, idx: u64) -> bool {
        self.box_.field_arr().get_item(idx)
    }

    #[avm_sdk::method]
    pub fn set(&self, idx: u64, value: bool) {
        self.box_.field_arr().set_item(idx, value);
    }

    #[avm_sdk::method(abi = "verify(bool[])void")]
    pub fn verify(&self, expected: ArrayBool) {
        avm_sdk::assert(self.box_.field_arr().read_all() == expected);
        avm_sdk::assert(!self.box_.field_a().get());
        avm_sdk::assert(self.box_.field_b().get());
        avm_sdk::assert(self.box_.field_padding().len() == 1);
        let mut expected_trailing = Array::new();
        expected_trailing.push(42u64);
        avm_sdk::assert(self.box_.field_trailing().read_all() == expected_trailing);
        avm_sdk::assert(self.box_.length_checked() == 4118 + (expected.len() + 7) / 8);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
