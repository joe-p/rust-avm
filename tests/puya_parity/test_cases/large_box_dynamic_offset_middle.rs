#![no_std]

use avm_sdk::{Array, FixedBytes, StateBox};

pub type ArrayU64 = Array<u64>;
pub type Bytes4096 = FixedBytes<4096>;
pub type LargeBytes = Array<Bytes4096>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Child {
    pub foo: u64,
    pub arr: ArrayU64,
    pub bar: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Parent {
    pub baz: u64,
    pub nested: Child,
    pub buz: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct DynamicOffsets {
    pub pad1: LargeBytes,
    pub nested: Parent,
    pub pad2: LargeBytes,
}

#[avm_sdk::contract]
pub struct DynamicOffsetMiddle {
    #[state(key = "box")]
    box_: StateBox<DynamicOffsets>,
}

#[avm_sdk::contract]
impl DynamicOffsetMiddle {
    #[avm_sdk::method]
    pub fn bootstrap(&self) {
        self.box_.set(DynamicOffsets {
            pad1: LargeBytes::new(),
            nested: Parent {
                baz: 1,
                nested: Child {
                    foo: 2,
                    arr: ArrayU64::new(),
                    bar: 3,
                },
                buz: 4,
            },
            pad2: LargeBytes::new(),
        });
        self.box_.field_pad1().append(Bytes4096::zero());
        self.verify(ArrayU64::new());
    }

    #[avm_sdk::method(abi = "concat(uint64[])void")]
    pub fn concat(&self, array: ArrayU64) {
        self.box_.field_nested().field_nested().field_arr().extend(array);
    }

    #[avm_sdk::method]
    pub fn append(&self, value: u64) {
        self.box_.field_nested().field_nested().field_arr().append(value);
    }

    #[avm_sdk::method]
    pub fn pop(&self) -> u64 {
        self.box_.field_nested().field_nested().field_arr().pop()
    }

    #[avm_sdk::method(abi = "verify(uint64[])void")]
    pub fn verify(&self, expected: ArrayU64) {
        let p = self.box_.field_nested();
        let c = p.field_nested();
        avm_sdk::assert(p.field_baz().get() == 1);
        avm_sdk::assert(c.field_foo().get() == 2);
        avm_sdk::assert(c.field_bar().get() == 3);
        avm_sdk::assert(p.field_buz().get() == 4);
        avm_sdk::assert(c.field_arr().read_all() == expected);
        avm_sdk::assert(self.box_.field_pad1().len() == 1);
        avm_sdk::assert(self.box_.field_pad2().len() == 0);
        avm_sdk::assert(self.box_.length_checked() > 4096);
    }

    #[avm_sdk::method]
    pub fn get(&self, idx: u64) -> u64 {
        self.box_.field_nested().field_nested().field_arr().get_item(idx)
    }

    #[avm_sdk::method]
    pub fn set(&self, idx: u64, value: u64) {
        self.box_.field_nested().field_nested().field_arr().set_item(idx, value);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
