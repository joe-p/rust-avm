#![no_std]

use puya_sdk::{Bytes, FixedBytes, arc4, arc4_struct, contract, event, method};

pub type Tag4 = FixedBytes<4>;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Child {
    pub foo: u64,
    pub bar: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Parent {
    pub baz: u64,
    pub child: Child,
    pub tag: Tag4,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NestedEvent {
    pub parent: Parent,
    pub tag: Tag4,
}

#[contract]
pub struct InferredSelectors;

#[contract]
impl InferredSelectors {
    #[method(events = ["NestedEvent"])]
    pub fn emit_nested(&self, value: Parent) -> Parent {
        arc4::emit(NestedEvent {
            parent: value,
            tag: value.tag,
        });
        value
    }

    #[method]
    pub fn get_selector(&self) -> Bytes {
        arc4::method_selector(InferredSelectors::emit_nested)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
