#![no_std]

use avm_sdk::{Array, FixedBytes, StateBox};

pub type Bytes4096 = FixedBytes<4096>;
pub type LargeBytes = Array<Bytes4096>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Child {
    pub foo: u64,
    pub bar: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Parent {
    pub baz: u64,
    pub simple: Child,
    pub buz: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GrandParent {
    pub a: u64,
    pub arr: Array<Parent>,
    pub b: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructWithNestedArray {
    pub nested: GrandParent,
    pub padding: LargeBytes,
}

#[avm_sdk::contract]
pub struct NestedArrayUInt64 {
    #[state(key = "box")]
    box_: StateBox<StructWithNestedArray>,
}

#[avm_sdk::contract]
impl NestedArrayUInt64 {
    #[avm_sdk::method]
    pub fn bootstrap(&self) {
        self.box_.set(StructWithNestedArray {
            nested: GrandParent {
                a: 1,
                arr: Array::new(),
                b: 2,
            },
            padding: LargeBytes::new(),
        });
        self.box_.field_padding().append(Bytes4096::zero());
        self.verify(Array::new());
    }

    #[avm_sdk::method(abi = "append((uint64,(uint64,uint64),uint64))void")]
    pub fn append(&self, value: Parent) {
        self.box_.field_nested().field_arr().append(value);
    }

    #[avm_sdk::method(abi = "concat((uint64,(uint64,uint64),uint64)[])void")]
    pub fn concat(&self, array: Array<Parent>) {
        self.box_.field_nested().field_arr().extend(array);
    }

    #[avm_sdk::method(abi = "pop()(uint64,(uint64,uint64),uint64)")]
    pub fn pop(&self) -> Parent {
        self.box_.field_nested().field_arr().pop()
    }

    #[avm_sdk::method(abi = "get(uint64)(uint64,(uint64,uint64),uint64)")]
    pub fn get(&self, idx: u64) -> Parent {
        self.box_.field_nested().field_arr().get_item(idx)
    }

    #[avm_sdk::method(abi = "set(uint64,(uint64,(uint64,uint64),uint64))void")]
    pub fn set(&self, idx: u64, value: Parent) {
        self.box_.field_nested().field_arr().set_item(idx, value);
    }

    #[avm_sdk::method(abi = "verify((uint64,(uint64,uint64),uint64)[])void")]
    pub fn verify(&self, expected: Array<Parent>) {
        let gp = self.box_.field_nested();
        avm_sdk::assert(gp.field_arr().read_all() == expected);
        avm_sdk::assert(gp.field_a().get() == 1);
        avm_sdk::assert(gp.field_b().get() == 2);
        avm_sdk::assert(self.box_.field_padding().len() == 1);
        avm_sdk::assert(self.box_.length_checked() > 4096);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
