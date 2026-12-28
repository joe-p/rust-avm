#![no_std]

use avm_sdk::arc4::{self, Bool, Byte, DynamicBytes, UInt64, UInt512};
use avm_sdk::{Address, DynamicArray, StaticArray, arc4_struct, contract, method};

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
        avm_sdk::assert(a == UInt64::from_u64(0));
        avm_sdk::assert(b == DynamicBytes::from_slice(b"Hello World"));
        avm_sdk::assert(c == arc4::String::from_str("Hello World"));
        avm_sdk::assert(d == UInt512::zero());
        avm_sdk::assert(e == true);
    }

    #[method]
    pub fn check_uint64_arrays(
        &self,
        dyn_arr: DynamicArray<UInt64>,
        static_arr: StaticArray<UInt64, 3>,
    ) {
        avm_sdk::assert(dyn_arr.len() == 3);
        avm_sdk::assert(static_arr.len() == 3);
    }

    #[method(abi = "check_static_arrays((uint64,address)[],(uint64,address)[3])void")]
    pub fn check_static_arrays(
        &self,
        dyn_arr: DynamicArray<MyStructARC4>,
        static_arr: StaticArray<MyStructARC4, 3>,
    ) {
        avm_sdk::assert(dyn_arr.len() == 3);
        avm_sdk::assert(static_arr.len() == 3);
    }

    #[method(abi = "check_dynamic_arrays((uint64,address,byte[])[],(uint64,address,byte[])[3])void")]
    pub fn check_dynamic_arrays(
        &self,
        dyn_arr: DynamicArray<MyDynStructARC4>,
        static_arr: StaticArray<MyDynStructARC4, 3>,
    ) {
        avm_sdk::assert(dyn_arr.len() == 3);
        avm_sdk::assert(static_arr.len() == 3);
    }

    #[method(abi = "check_bytes32(byte[32])void")]
    pub fn check_bytes32(&self, b: Bytes32) {
        avm_sdk::assert(b.len() == 32);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
