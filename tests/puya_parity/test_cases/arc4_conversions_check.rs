#![no_std]

use puya_sdk::arc4::{self, Bool, Byte, DynamicBytes, UInt64, UInt512};
use puya_sdk::{Address, DynamicArray, StaticArray, arc4_struct, assert, contract, method};

type Bytes32 = StaticArray<Byte, 32>;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyStructARC4 {
    pub num: UInt64,
    pub acc: Address,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyDynStructARC4 {
    pub num: UInt64,
    pub acc: Address,
    pub bites: DynamicBytes,
}

#[contract]
pub struct CheckApp;

#[contract]
impl CheckApp {
    #[method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[method]
    pub fn check_primitives(
        &self,
        a: UInt64,
        b: DynamicBytes,
        c: arc4::String,
        d: UInt512,
        e: Bool,
    ) {
        assert(a == UInt64::from_u64(0));
        assert(b == DynamicBytes::from_slice(b"Hello World"));
        assert(c == arc4::String::from_str("Hello World"));
        assert(d == UInt512::zero());
        assert(e == true);
    }

    #[method]
    pub fn check_uint64_arrays(
        &self,
        dyn_arr: DynamicArray<UInt64>,
        static_arr: StaticArray<UInt64, 3>,
    ) {
        assert(dyn_arr.len() == 3);
        assert(static_arr.len() == 3);
    }

    #[method]
    pub fn check_static_arrays(
        &self,
        dyn_arr: DynamicArray<MyStructARC4>,
        static_arr: StaticArray<MyStructARC4, 3>,
    ) {
        assert(dyn_arr.len() == 3);
        assert(static_arr.len() == 3);
    }

    #[method]
    pub fn check_dynamic_arrays(
        &self,
        dyn_arr: DynamicArray<MyDynStructARC4>,
        static_arr: StaticArray<MyDynStructARC4, 3>,
    ) {
        assert(dyn_arr.len() == 3);
        assert(static_arr.len() == 3);
    }

    #[method]
    pub fn check_bytes32(&self, b: Bytes32) {
        assert(b.len() == 32);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
