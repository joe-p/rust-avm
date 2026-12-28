#![no_std]

use avm_sdk::{Array, FixedBytes, StateBox};

pub type Bytes4096 = FixedBytes<4096>;
pub type LargeBytes = Array<Bytes4096>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Child {
    pub uint: u64,
    pub bool_: bool,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Parent {
    pub child: Child,
    pub bar: u64,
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
pub struct ItemWithArray {
    pub arr: Array<u64>,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructWithNestedArray {
    pub grand: GrandParent,
    pub padding: LargeBytes,
    pub items: Array<ItemWithArray>,
}

#[avm_sdk::contract]
pub struct NestedItemArrayUInt64 {
    #[state(key = "box")]
    box_: StateBox<StructWithNestedArray>,
}

#[avm_sdk::contract]
impl NestedItemArrayUInt64 {
    #[avm_sdk::method]
    pub fn bootstrap(&self) {
        let mut init_arr = Array::new();
        init_arr.push(Parent {
            child: Child {
                uint: 42,
                bool_: true,
            },
            bar: 123,
        });
        let mut init_items = Array::new();
        init_items.push(ItemWithArray { arr: Array::new() });
        self.box_.set(StructWithNestedArray {
            grand: GrandParent {
                a: 1,
                arr: init_arr,
                b: 2,
            },
            padding: LargeBytes::new(),
            items: init_items,
        });
        self.box_.field_padding().append(Bytes4096::zero());
        avm_sdk::assert(self.box_.length_checked() > 4096);
    }

    #[avm_sdk::method(abi = "append(((uint64,bool),uint64))void")]
    pub fn append(&self, value: Parent) {
        self.box_.field_grand().field_arr().append(value);
    }

    #[avm_sdk::method(abi = "pop()((uint64,bool),uint64)")]
    pub fn pop(&self) -> Parent {
        self.box_.field_grand().field_arr().pop()
    }

    #[avm_sdk::method]
    pub fn nested_uint(&self, idx: u64) -> u64 {
        self.box_
            .field_grand()
            .field_arr()
            .at(idx)
            .field_child()
            .field_uint()
            .get()
    }

    #[avm_sdk::method]
    pub fn nested_bool(&self, idx: u64) -> bool {
        self.box_
            .field_grand()
            .field_arr()
            .at(idx)
            .field_child()
            .field_bool_()
            .get()
    }

    #[avm_sdk::method]
    pub fn nested_arr_append(&self, item_idx: u64, value: u64) {
        let mut root = self.box_.get();
        let mut item = root.items.get(item_idx);
        item.arr.push(value);
        root.items.set(item_idx, item);
        self.box_.set(root);
    }

    #[avm_sdk::method]
    pub fn nested_arr_pop(&self, item_idx: u64) -> u64 {
        let mut root = self.box_.get();
        let mut item = root.items.get(item_idx);
        let popped = item.arr.pop();
        root.items.set(item_idx, item);
        self.box_.set(root);
        popped
    }

    #[avm_sdk::method(abi = "dynamic_append((uint64[]))void")]
    pub fn dynamic_append(&self, item: ItemWithArray) {
        let mut root = self.box_.get();
        root.items.push(item);
        self.box_.set(root);
    }

    #[avm_sdk::method(abi = "dynamic_pop()(uint64[])")]
    pub fn dynamic_pop(&self) -> ItemWithArray {
        let mut root = self.box_.get();
        let popped = root.items.pop();
        self.box_.set(root);
        popped
    }

    #[avm_sdk::method]
    pub fn clear_padding(&self) {
        let _discarded = self.box_.field_padding().pop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
