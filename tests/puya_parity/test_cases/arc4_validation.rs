#![no_std]

use avm_sdk::arc4::{
    self, Address, Bool, Byte, DynamicBytes, UFixed, UInt8, UInt64, UInt512,
};
use avm_sdk::{
    Array, Bytes, DynamicArray, FixedArray, GlobalState, ImmutableArray, ImmutableFixedArray,
    StaticArray, String, arc4_struct, contract, method,
};

type Arc4StaticTuple = (UInt64, UInt8);
type Arc4DynamicTuple = (UInt64, UInt8, arc4::String);

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Arc4StaticStruct {
    pub a: UInt64,
    pub b: UInt8,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Arc4DynamicStruct {
    pub a: UInt64,
    pub b: UInt8,
    pub c: arc4::String,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WithABool {
    pub a: UInt8,
    pub b: DynamicBytes,
    pub c: Bool,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NativeStaticStruct {
    pub a: u64,
    pub b: UInt8,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NativeDynamicStruct {
    pub a: u64,
    pub b: UInt8,
    pub c: String,
}

#[contract(state_totals(global_bytes = 1))]
pub struct ValidationContract {
    #[state(key = "v")]
    pub raw: GlobalState<Bytes>,
}

#[contract]
impl ValidationContract {
    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_uint64(&self, value: Bytes) {
        UInt64::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_uint8(&self, value: Bytes) {
        UInt8::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_uint512(&self, value: Bytes) {
        UInt512::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_ufixed64(&self, value: Bytes) {
        UFixed::<64, 2>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_uint8_arr(&self, value: Bytes) {
        DynamicArray::<UInt8>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_uint8_arr3(&self, value: Bytes) {
        StaticArray::<UInt8, 3>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_bool(&self, value: Bytes) {
        Bool::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_byte(&self, value: Bytes) {
        Byte::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_string(&self, value: Bytes) {
        arc4::String::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_bytes(&self, value: Bytes) {
        DynamicBytes::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_address(&self, value: Bytes) {
        Address::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_account(&self, value: Bytes) {
        Address::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_bool_arr(&self, value: Bytes) {
        DynamicArray::<Bool>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_bool_arr3(&self, value: Bytes) {
        StaticArray::<Bool, 3>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_static_tuple(&self, value: Bytes) {
        arc4::validate_bytes::<Arc4StaticTuple>(value);
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_dynamic_tuple(&self, value: Bytes) {
        arc4::validate_bytes::<Arc4DynamicTuple>(value);
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_static_struct(&self, value: Bytes) {
        arc4::validate_bytes::<Arc4StaticStruct>(value);
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_dynamic_struct(&self, value: Bytes) {
        arc4::validate_bytes::<Arc4DynamicStruct>(value);
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_static_struct_arr(&self, value: Bytes) {
        DynamicArray::<Arc4StaticStruct>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_static_struct_arr3(&self, value: Bytes) {
        StaticArray::<Arc4StaticStruct, 3>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_dynamic_struct_arr(&self, value: Bytes) {
        DynamicArray::<Arc4DynamicStruct>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_dynamic_struct_arr3(&self, value: Bytes) {
        StaticArray::<Arc4DynamicStruct, 3>::from_bytes_unchecked(value).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_dynamic_struct_with_a_bool(&self, value: Bytes) {
        arc4::validate_bytes::<WithABool>(value);
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_native_static_struct(&self, value: Bytes) {
        self.raw.set(value);
        arc4::validate_bytes::<NativeStaticStruct>(self.raw.get());
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_native_dynamic_struct(&self, value: Bytes) {
        self.raw.set(value);
        arc4::validate_bytes::<NativeDynamicStruct>(self.raw.get());
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_native_static_struct_arr(&self, value: Bytes) {
        self.raw.set(value);
        Array::<NativeStaticStruct>::from_bytes_unchecked(self.raw.get()).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_native_static_struct_arr3(&self, value: Bytes) {
        self.raw.set(value);
        FixedArray::<NativeStaticStruct, 3>::from_bytes_unchecked(self.raw.get()).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_native_dynamic_struct_arr(&self, value: Bytes) {
        self.raw.set(value);
        Array::<NativeDynamicStruct>::from_bytes_unchecked(self.raw.get()).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_native_dynamic_struct_arr3(&self, value: Bytes) {
        self.raw.set(value);
        FixedArray::<NativeDynamicStruct, 3>::from_bytes_unchecked(self.raw.get()).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_native_dynamic_struct_imm_arr(&self, value: Bytes) {
        self.raw.set(value);
        ImmutableArray::<Arc4DynamicStruct>::from_bytes_unchecked(self.raw.get()).validate();
    }

    #[method(validate_encoding = "unsafe_disabled")]
    pub fn validate_native_dynamic_struct_imm_arr3(&self, value: Bytes) {
        self.raw.set(value);
        ImmutableFixedArray::<Arc4DynamicStruct, 3>::from_bytes_unchecked(self.raw.get())
            .validate();
    }

    #[method]
    pub fn decode_uint64_with_validate(&self, value: Bytes) {
        let _ = arc4::decode::<u64>(value);
    }

    #[method]
    pub fn decode_uint64_without_validate(&self, value: Bytes) {
        let _ = arc4::decode_unchecked::<u64>(value);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
