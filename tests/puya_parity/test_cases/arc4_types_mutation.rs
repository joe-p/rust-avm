#![no_std]

use avm_sdk::arc4::{self, Bool, UInt8};
use avm_sdk::{Bytes, DynamicArray, StaticArray, approval, arc4_struct, clear};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TestStruct {
    pub b_val: Bool,
    pub u_val: UInt8,
    pub s_val_1: arc4::String,
    pub s_val_2: arc4::String,
}

fn dynamic_array_fixed_size() {
    let mut arr = DynamicArray::from((UInt8::from_u64(1), UInt8::from_u64(2)));
    arr.append(UInt8::from_u64(50));
    let copy = arr.copy();
    arr.extend(copy);
    arr.extend(DynamicArray::from((UInt8::from_u64(4), UInt8::from_u64(90))));
    let popped = arr.pop();
    avm_sdk::assert(popped == UInt8::from_u64(90));
    avm_sdk::assert(arr.len() == 7);
}

fn dynamic_array_bool() {
    let t = Bool::new(true);
    let f = Bool::new(false);
    let mut arr = DynamicArray::from((t, f));
    avm_sdk::assert(arr.as_bytes() == Bytes::from_slice(avm_sdk::hex!("000280")));
    arr.extend(DynamicArray::from((t, f)));
    avm_sdk::assert(arr.as_bytes() == Bytes::from_slice(avm_sdk::hex!("0004a0")));
    let copy = arr.copy();
    arr.extend(copy);
    arr.append(t);
    avm_sdk::assert(arr.len() == 9);
    avm_sdk::assert(arr.pop() == true);
    avm_sdk::assert(arr.pop() == false);
}

fn dynamic_array_string() {
    let mut arr = DynamicArray::from((
        arc4::String::from_str("Hello"),
        arc4::String::from_str("World"),
    ));
    arr.extend(DynamicArray::from((
        arc4::String::from_str("Foo"),
        arc4::String::from_str("Bar"),
    )));
    let copy = arr.copy();
    arr.extend(copy);
    arr.set(3, arc4::String::from_str("LongerReplacementString"));
    arr.set(5, arc4::String::from_str("X"));
    avm_sdk::assert(arr.get(3) == arc4::String::from_str("LongerReplacementString"));
    avm_sdk::assert(arr.get(5) == arc4::String::from_str("X"));
    let _ = arr.pop();
    let _ = arr.pop();
    avm_sdk::assert(arr.len() == 6);
}

fn array_of_array_dynamic() {
    let mut outer = DynamicArray::<DynamicArray<UInt8>>::new();
    avm_sdk::assert(outer.as_bytes() == Bytes::from_slice(avm_sdk::hex!("0000")));
    outer.append(DynamicArray::from((UInt8::from_u64(10),)));
    outer.append(DynamicArray::from((UInt8::from_u64(20),)));

    let mut inner0 = outer.get(0);
    inner0.append(UInt8::from_u64(255));
    outer.set(0, inner0);
    avm_sdk::assert(outer.get(0).len() == 2);
    avm_sdk::assert(outer.get(0).get(1) == UInt8::from_u64(255));

    let mut inner0 = outer.get(0);
    inner0.set(1, UInt8::from_u64(0));
    outer.set(0, inner0);
    avm_sdk::assert(outer.get(0).get(1) == UInt8::from_u64(0));
}

fn array_of_array_static() {
    let mut outer = StaticArray::<StaticArray<UInt8, 2>, 2>::from((
        StaticArray::from((UInt8::from_u64(10), UInt8::from_u64(9))),
        StaticArray::from((UInt8::from_u64(64), UInt8::from_u64(128))),
    ));
    avm_sdk::assert(outer.as_bytes() == Bytes::from_slice(avm_sdk::hex!("0a094080")));
    outer.set(0, StaticArray::from((UInt8::from_u64(255), UInt8::from_u64(254))));
    let mut inner1 = outer.get(1);
    inner1.set(0, UInt8::from_u64(1));
    outer.set(1, inner1);
    avm_sdk::assert(outer.as_bytes() == Bytes::from_slice(avm_sdk::hex!("fffe0180")));
}

fn index_assign() {
    let mut d_u8 = DynamicArray::from((UInt8::from_u64(1), UInt8::from_u64(2)));
    d_u8.set(0, UInt8::from_u64(255));
    avm_sdk::assert(d_u8.as_bytes() == Bytes::from_slice(avm_sdk::hex!("0002ff02")));

    let mut s_u8 = StaticArray::<UInt8, 2>::from((UInt8::from_u64(1), UInt8::from_u64(2)));
    s_u8.set(1, UInt8::from_u64(255));
    avm_sdk::assert(s_u8.as_bytes() == Bytes::from_slice(avm_sdk::hex!("01ff")));

    let mut d_b = DynamicArray::from((Bool::new(true), Bool::new(false)));
    d_b.set(1, Bool::new(true));
    avm_sdk::assert(d_b.as_bytes() == Bytes::from_slice(avm_sdk::hex!("0002c0")));

    let mut s_b = StaticArray::<Bool, 2>::from((Bool::new(true), Bool::new(false)));
    s_b.set(0, Bool::new(false));
    s_b.set(1, Bool::new(true));
    avm_sdk::assert(s_b.as_bytes() == Bytes::from_slice(avm_sdk::hex!("40")));
}

fn struct_assign() {
    let mut s = TestStruct {
        b_val: Bool::new(true),
        u_val: UInt8::from_u64(50),
        s_val_1: arc4::String::from_str("Happy"),
        s_val_2: arc4::String::from_str("Days"),
    };
    s.b_val = Bool::new(false);
    s.u_val = UInt8::from_u64(12);
    s.s_val_1 = arc4::String::from_str("Hmm");
    s.s_val_2 = arc4::String::from_str("Oh well");
    avm_sdk::assert(!s.b_val.native());
    avm_sdk::assert(s.u_val == UInt8::from_u64(12));
    avm_sdk::assert(s.s_val_1 == arc4::String::from_str("Hmm"));
    avm_sdk::assert(s.s_val_2 == arc4::String::from_str("Oh well"));
}

fn array_concat() {
    let mut a = DynamicArray::from((UInt8::from_u64(1), UInt8::from_u64(2)));
    let b = a + DynamicArray::from((UInt8::from_u64(3), UInt8::from_u64(4)));
    avm_sdk::assert(b.len() == 4);
    a.extend(DynamicArray::from((UInt8::from_u64(5),)));
    avm_sdk::assert(a.len() == 3);

    let s1 = DynamicArray::from((arc4::String::from_str("Hello"),));
    let s2 = DynamicArray::from((arc4::String::from_str("World"),));
    let s3 = s1 + s2;
    avm_sdk::assert(s3.len() == 2);
    avm_sdk::assert(s3.get(1) == arc4::String::from_str("World"));
}

#[approval]
pub fn approval() -> u64 {
    dynamic_array_fixed_size();
    dynamic_array_bool();
    dynamic_array_string();
    array_of_array_dynamic();
    array_of_array_static();
    index_assign();
    struct_assign();
    array_concat();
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
