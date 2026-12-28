#![no_std]

use avm_sdk::arc4::{self, UInt64};
use avm_sdk::{
    Address, AppId, AssetId, Bytes, DynamicArray, StaticArray, String, UInt512 as BigUInt,
    approval, arc4_struct, clear, global,
};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NativeStruct {
    pub a: u64,
    pub b: bool,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Arc4Struct {
    pub x: UInt64,
    pub y: arc4::String,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyNamedTuple {
    pub x: u64,
    pub y: String,
}

#[approval]
pub fn approval() -> u64 {
    // 1. NativeStruct
    let ns = NativeStruct { a: 1, b: true };
    let ns_enc = arc4::encode(ns);
    avm_sdk::assert(ns_enc == Bytes::from_slice(avm_sdk::hex!("000000000000000180")));
    avm_sdk::assert(arc4::decode::<NativeStruct>(ns_enc) == ns);

    // 2. Arc4Struct (dynamic)
    let a4s = Arc4Struct {
        x: UInt64::from_u64(42),
        y: arc4::String::from_str("hello"),
    };
    avm_sdk::assert(arc4::decode::<Arc4Struct>(arc4::encode(a4s)) == a4s);

    // 3. u64
    let u_enc = arc4::encode(42u64);
    avm_sdk::assert(u_enc == Bytes::from_slice(avm_sdk::hex!("000000000000002a")));
    avm_sdk::assert(arc4::decode::<u64>(u_enc) == 42);

    // 4. BigUInt
    let b_val = BigUInt::from_u64(42);
    let b_enc = arc4::encode(b_val);
    avm_sdk::assert(b_enc.len() == 64);
    avm_sdk::assert(arc4::decode::<BigUInt>(b_enc) == b_val);

    // 5. String
    let s_enc = arc4::encode(String::from_str("hello"));
    avm_sdk::assert(s_enc == Bytes::from_slice(avm_sdk::hex!("000568656c6c6f")));
    avm_sdk::assert(arc4::decode::<String>(s_enc) == String::from_str("hello"));

    // 6. Bytes
    let by_enc = arc4::encode(Bytes::from_slice(&[1, 2, 3]));
    avm_sdk::assert(by_enc == Bytes::from_slice(avm_sdk::hex!("0003010203")));
    avm_sdk::assert(arc4::decode::<Bytes>(by_enc) == Bytes::from_slice(&[1, 2, 3]));

    // 7. bool
    avm_sdk::assert(arc4::encode(true) == Bytes::from_slice(&[0x80]));
    avm_sdk::assert(arc4::encode(false) == Bytes::from_slice(&[0x00]));
    avm_sdk::assert(arc4::decode::<bool>(Bytes::from_slice(&[0x80])));
    avm_sdk::assert(!arc4::decode::<bool>(Bytes::from_slice(&[0x00])));

    // 8. Address
    let z = global::zero_address();
    let z_enc = arc4::encode(z);
    avm_sdk::assert(z_enc.len() == 32);
    avm_sdk::assert(arc4::decode::<Address>(z_enc) == z);

    // 9. AssetId
    let as_enc = arc4::encode(AssetId(42));
    avm_sdk::assert(as_enc == Bytes::from_slice(avm_sdk::hex!("000000000000002a")));
    avm_sdk::assert(arc4::decode::<AssetId>(as_enc) == AssetId(42));

    // 10. AppId
    let ap_enc = arc4::encode(AppId(123));
    avm_sdk::assert(ap_enc == Bytes::from_slice(avm_sdk::hex!("000000000000007b")));
    avm_sdk::assert(arc4::decode::<AppId>(ap_enc) == AppId(123));

    // 11. arc4::UInt64
    let a64_enc = arc4::encode(UInt64::from_u64(42));
    avm_sdk::assert(a64_enc == Bytes::from_slice(avm_sdk::hex!("000000000000002a")));
    avm_sdk::assert(arc4::decode::<UInt64>(a64_enc) == UInt64::from_u64(42));

    // 12. arc4::String
    let as4_enc = arc4::encode(arc4::String::from_str("hello"));
    avm_sdk::assert(as4_enc == Bytes::from_slice(avm_sdk::hex!("000568656c6c6f")));
    avm_sdk::assert(arc4::decode::<arc4::String>(as4_enc) == arc4::String::from_str("hello"));

    // 13. Native tuple (u64, u64)
    let t_enc = arc4::encode((1u64, 2u64));
    avm_sdk::assert(
        t_enc == Bytes::from_slice(avm_sdk::hex!("00000000000000010000000000000002")),
    );
    avm_sdk::assert(arc4::decode::<(u64, u64)>(t_enc) == (1u64, 2u64));

    // 14. NamedTuple (dynamic)
    let nt = MyNamedTuple {
        x: 7,
        y: String::from_str("world"),
    };
    avm_sdk::assert(arc4::decode::<MyNamedTuple>(arc4::encode(nt)) == nt);

    // 15. DynamicArray<UInt64>
    let da = DynamicArray::from((UInt64::from_u64(1), UInt64::from_u64(2)));
    avm_sdk::assert(arc4::decode::<DynamicArray<UInt64>>(arc4::encode(da)) == da);

    // 16. StaticArray<UInt64, 2>
    let sa = StaticArray::<UInt64, 2>::from((UInt64::from_u64(3), UInt64::from_u64(4)));
    avm_sdk::assert(arc4::decode::<StaticArray<UInt64, 2>>(arc4::encode(sa)) == sa);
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
