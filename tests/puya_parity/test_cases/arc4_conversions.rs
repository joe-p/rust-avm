#![no_std]

use avm_sdk::arc4::{self, Bool, Byte, DynamicBytes, UInt64, UInt512};
use avm_sdk::{
    Address, Bytes, DynamicArray, ImmutableArray, StaticArray, String, UInt512 as BigUInt,
    arc4_struct, contract, method, tx,
};

type Bytes32 = StaticArray<Byte, 32>;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyStruct {
    pub num: u64,
    pub acc: Address,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyStructARC4 {
    pub num: UInt64,
    pub acc: Address,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyDynStruct {
    pub num: u64,
    pub acc: Address,
    pub bites: Bytes,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyDynStructARC4 {
    pub num: UInt64,
    pub acc: Address,
    pub bites: DynamicBytes,
}

#[contract]
pub struct TestContract;

#[contract]
impl TestContract {
    #[method]
    pub fn test_literal_encoding(&self) {
        avm_sdk::assert(arc4::encode(0u64) == UInt64::from_u64(0).as_bytes());
        avm_sdk::assert(
            arc4::encode(Bytes::from_str("Hello World"))
                == DynamicBytes::from_slice(b"Hello World").as_bytes(),
        );
        avm_sdk::assert(
            arc4::encode(String::from_str("Hello World"))
                == arc4::String::from_str("Hello World").as_bytes(),
        );
        avm_sdk::assert(arc4::encode(BigUInt::zero()) == UInt512::zero().as_bytes());
        avm_sdk::assert(arc4::encode(true) == Bool::new(true).as_bytes());
    }

    #[method]
    pub fn test_native_encoding(
        &self,
        a: u64,
        b: Bytes,
        c: String,
        d: BigUInt,
        e: bool,
    ) {
        avm_sdk::assert(arc4::encode(a) == UInt64::from_u64(a).as_bytes());
        avm_sdk::assert(arc4::encode(b) == DynamicBytes::new(b).as_bytes());
        avm_sdk::assert(arc4::encode(c) == arc4::String::from_native(c).as_bytes());
        avm_sdk::assert(arc4::encode(d) == UInt512::from_biguint(d).as_bytes());
        avm_sdk::assert(arc4::encode(e) == Bool::new(e).as_bytes());
    }

    #[method]
    pub fn test_arc4_encoding(
        &self,
        a: UInt64,
        b: DynamicBytes,
        c: arc4::String,
        d: UInt512,
        e: Bool,
    ) {
        avm_sdk::assert(arc4::encode(a) == a.as_bytes());
        avm_sdk::assert(arc4::encode(b) == b.as_bytes());
        avm_sdk::assert(arc4::encode(c) == c.as_bytes());
        avm_sdk::assert(arc4::encode(d) == d.as_bytes());
        avm_sdk::assert(arc4::encode(e) == e.as_bytes());
    }

    #[method]
    pub fn test_array_uint64_encoding(&self) {
        let imm = ImmutableArray::from((1u64, 2u64, 3u64));
        let dyn_a4 = DynamicArray::from((
            UInt64::from_u64(1),
            UInt64::from_u64(2),
            UInt64::from_u64(3),
        ));
        avm_sdk::assert(arc4::encode(imm) == dyn_a4.as_bytes());

        let tup = (1u64, 2u64, 3u64);
        let static_a4 = StaticArray::<UInt64, 3>::from((
            UInt64::from_u64(1),
            UInt64::from_u64(2),
            UInt64::from_u64(3),
        ));
        avm_sdk::assert(arc4::encode(tup) == static_a4.as_bytes());
    }

    #[method]
    pub fn test_array_static_encoding(&self) {
        let s = MyStruct {
            num: 1,
            acc: tx::sender(),
        };
        let a4 = MyStructARC4 {
            num: UInt64::from_u64(1),
            acc: tx::sender(),
        };
        let imm = ImmutableArray::from((s, s, s));
        let dyn_a4 = DynamicArray::from((a4, a4, a4));
        avm_sdk::assert(arc4::encode(imm) == dyn_a4.as_bytes());

        let tup = (s, s, s);
        let static_a4 = StaticArray::<MyStructARC4, 3>::from((a4, a4, a4));
        avm_sdk::assert(arc4::encode(tup) == static_a4.as_bytes());
    }

    #[method]
    pub fn test_array_dynamic_encoding(&self) {
        let s = MyDynStruct {
            num: 1,
            acc: tx::sender(),
            bites: Bytes::from_str("hi"),
        };
        let a4 = MyDynStructARC4 {
            num: UInt64::from_u64(1),
            acc: tx::sender(),
            bites: DynamicBytes::from_slice(b"hi"),
        };
        let imm = ImmutableArray::from((s, s, s));
        let dyn_a4 = DynamicArray::from((a4, a4, a4));
        avm_sdk::assert(arc4::encode(imm) == dyn_a4.as_bytes());

        let tup = (s, s, s);
        let static_a4 = StaticArray::<MyDynStructARC4, 3>::from((a4, a4, a4));
        avm_sdk::assert(arc4::encode(tup) == static_a4.as_bytes());
    }

    #[method]
    pub fn test_bytes_to_fixed(&self, wrong_size: bool) {
        let raw = if wrong_size {
            Bytes::bzero(64)
        } else {
            Bytes::bzero(32)
        };
        let fixed = Bytes32::from_bytes(raw);
        avm_sdk::assert(fixed.len() == 32);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
