#![no_std]

use avm_sdk::arc4::{Bool, Byte, DynamicBytes, UFixed, UInt64};
use avm_sdk::{Bytes, approval, arc4_struct, clear};

type Decimal9 = UFixed<64, 9>;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Vector {
    pub x: Decimal9,
    pub y: Decimal9,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Flags {
    pub a: Bool,
    pub b: Bool,
    pub c: Bool,
    pub d: Bool,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct VectorFlags {
    pub vector: Vector,
    pub flags: Flags,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FrozenButMutable {
    pub mutable: DynamicBytes,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FrozenAndImmutable {
    pub one: UInt64,
    pub two: UInt64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EmptyStruct {}

fn add_decimal(a: Decimal9, b: Decimal9) -> Decimal9 {
    Decimal9::from_raw_u64(a.as_bytes().as_u64() + b.as_bytes().as_u64())
}

#[approval]
pub fn approval() -> u64 {
    let v1 = Vector {
        y: avm_sdk::ufixed!("2.5", 64, 9),
        x: avm_sdk::ufixed!("1.5", 64, 9),
    };
    let v2 = Vector {
        x: add_decimal(v1.x, avm_sdk::ufixed!("0.5", 64, 9)),
        y: v1.y,
    };
    let v2_roundtrip = Vector::from_bytes(v2.to_bytes());
    avm_sdk::assert(v2 == v2_roundtrip);
    avm_sdk::log(v2.to_bytes());

    let flags = Flags {
        a: Bool::new(true),
        b: Bool::new(false),
        c: Bool::new(true),
        d: Bool::new(false),
    };
    avm_sdk::assert(flags.to_bytes() == Bytes::from_slice(&[0xa0]));
    avm_sdk::log(flags.to_bytes());

    let vf = VectorFlags { vector: v1, flags };
    avm_sdk::assert(vf.vector.x == avm_sdk::ufixed!("1.5", 64, 9));
    avm_sdk::assert(vf.flags.c == true);

    let fbm = FrozenButMutable {
        mutable: DynamicBytes::empty(),
    };
    let mut fbm_copy = fbm;
    fbm_copy.mutable.append(Byte::from_u64(42));
    avm_sdk::assert(fbm != fbm_copy);

    let fai = FrozenAndImmutable {
        one: UInt64::from_u64(1),
        two: UInt64::from_u64(2),
    };
    let fai2 = FrozenAndImmutable {
        two: UInt64::from_u64(123),
        ..fai
    };
    avm_sdk::assert(fai2.one == UInt64::from_u64(1));
    avm_sdk::assert(fai2.two == UInt64::from_u64(123));

    avm_sdk::assert(EmptyStruct {} == EmptyStruct {});
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
