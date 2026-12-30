#![no_std]

use puya_sdk::{Array, Bytes, FixedArray, GlobalState, Packable, String};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedStruct {
    pub a: u64,
    pub b: u64,
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NestedStruct {
    pub fixed: FixedStruct,
    pub c: u64,
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct DynamicStruct {
    pub a: u64,
    pub b: u64,
    pub c: Bytes,
    pub d: String,
    pub e: Array<FixedStruct>,
}

type FixedStruct3 = FixedArray<FixedStruct, 3>;

#[puya_macros::contract]
pub struct CallMe {
    pub fixed_struct: GlobalState<FixedStruct>,
    pub nested_struct: GlobalState<NestedStruct>,
    pub dynamic_struct: GlobalState<DynamicStruct>,
    pub fixed_arr: GlobalState<FixedStruct3>,
    pub native_arr: GlobalState<Array<FixedStruct>>,
}

#[puya_macros::contract]
impl CallMe {
    #[puya_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[puya_macros::method]
    pub fn fixed_struct_arg(&self, arg: FixedStruct) {
        self.fixed_struct.set(arg);
    }

    #[puya_macros::method]
    pub fn fixed_struct_ret(&self) -> FixedStruct {
        self.fixed_struct.value()
    }

    #[puya_macros::method]
    pub fn nested_struct_arg(&self, arg: NestedStruct) {
        self.nested_struct.set(arg);
    }

    #[puya_macros::method]
    pub fn nested_struct_ret(&self) -> NestedStruct {
        self.nested_struct.value()
    }

    #[puya_macros::method]
    pub fn dynamic_struct_arg(&self, arg: DynamicStruct) {
        self.dynamic_struct.set(arg);
    }

    #[puya_macros::method]
    pub fn dynamic_struct_ret(&self) -> DynamicStruct {
        self.dynamic_struct.value()
    }

    #[puya_macros::method]
    pub fn fixed_arr_arg(&self, arg: FixedStruct3) {
        self.fixed_arr.set(arg);
    }

    #[puya_macros::method]
    pub fn fixed_arr_ret(&self) -> FixedStruct3 {
        self.fixed_arr.value()
    }

    #[puya_macros::method]
    pub fn native_arr_arg(&self, arg: Array<FixedStruct>) {
        self.native_arr.set(arg);
    }

    #[puya_macros::method]
    pub fn native_arr_ret(&self) -> Array<FixedStruct> {
        self.native_arr.value()
    }

    #[puya_macros::method]
    pub fn log_it(&self) {
        puya_sdk::log(self.fixed_struct.value().to_bytes());
        puya_sdk::log(self.nested_struct.value().to_bytes());
        puya_sdk::log(self.dynamic_struct.value().to_bytes());
        puya_sdk::log(self.fixed_arr.value().to_bytes());
        puya_sdk::log(self.native_arr.value().to_bytes());
    }
}
