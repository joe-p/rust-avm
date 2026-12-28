#![no_std]

use avm_sdk::arc4::{self, Byte, UInt8, UInt16, UInt32};
use avm_sdk::{Bytes, DynamicArray, StaticArray, String, approval, clear, crypto};

type AliasedDynamicArray = DynamicArray<UInt16>;
type AliasedStaticArray = StaticArray<UInt8, 1>;
type HashResult = StaticArray<Byte, 32>;

fn hash_as_array(data: Bytes) -> HashResult {
    HashResult::from_bytes_unchecked(crypto::sha3_256(data))
}

#[approval]
pub fn approval() -> u64 {
    let dynamic_uint8_array = DynamicArray::from((UInt8::from_u64(1), UInt8::from_u64(2)));
    let mut total = 0u64;
    for item in dynamic_uint8_array {
        total += item.as_u64();
    }
    avm_sdk::assert(total == 3);
    avm_sdk::assert(dynamic_uint8_array.len() == 2);

    let aliased_dynamic: AliasedDynamicArray =
        DynamicArray::from((UInt16::from_u64(65), UInt16::from_u64(66)));
    let mut total_16 = 0u64;
    for (idx, item) in aliased_dynamic.into_iter().enumerate() {
        total_16 += item.as_u64() + (idx as u64);
    }
    avm_sdk::assert(total_16 == 132);

    let dynamic_string_array = DynamicArray::from((
        arc4::String::from_str("Hello"),
        arc4::String::from_str("World"),
    ));
    let mut joined = String::empty();
    for s in dynamic_string_array {
        joined = joined + s.native();
    }
    avm_sdk::assert(joined == String::from_str("HelloWorld"));

    let static_u32 = StaticArray::<UInt32, 4>::from((
        UInt32::from_u64(1),
        UInt32::from_u64(10),
        UInt32::from_u64(255),
        UInt32::from_u64(1921),
    ));
    let mut total_32 = 0u64;
    for item in static_u32 {
        total_32 += item.as_u64();
    }
    avm_sdk::assert(total_32 == 2187);

    // Unchecked oversized slice: iterates only 4 elements.
    let static_u8 = StaticArray::<UInt8, 4>::from_bytes_unchecked(Bytes::from_slice(&[
        1, 2, 3, 4, 5, 6,
    ]));
    let mut sum_u8 = 0u64;
    for item in static_u8 {
        sum_u8 += item.as_u64();
    }
    avm_sdk::assert(sum_u8 == 10);

    let mut aliased_static: AliasedStaticArray = StaticArray::from((UInt8::from_u64(101),));
    let idx = 0u64;
    avm_sdk::assert(aliased_static.get(0).as_u64() == 101);
    avm_sdk::assert(aliased_static.get(idx).as_u64() == 101);
    aliased_static.set(0, UInt8::from_u64(202));
    avm_sdk::assert(aliased_static.get(0) == UInt8::from_u64(202));

    let mut static_str = StaticArray::<arc4::String, 2>::from((
        arc4::String::from_str("Hello"),
        arc4::String::from_str("World"),
    ));
    static_str.set(1, arc4::String::from_str("Ping"));
    avm_sdk::assert(static_str.get(0) == arc4::String::from_str("Hello"));
    avm_sdk::assert(static_str.get(1) == arc4::String::from_str("Ping"));

    let hashed = hash_as_array(Bytes::from_str("hello"));
    avm_sdk::assert(hashed.len() == 32);
    avm_sdk::log(hashed.as_bytes());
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
