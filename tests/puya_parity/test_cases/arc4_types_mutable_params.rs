#![no_std]

use avm_sdk::arc4::{self, Bool, UInt8};
use avm_sdk::{StaticArray, approval, arc4_struct, clear};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TestStruct {
    pub b_val: Bool,
    pub u_val: UInt8,
    pub s_val_1: arc4::String,
    pub s_val_2: arc4::String,
}

type TestArray = StaticArray<UInt8, 4>;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructWithArray {
    pub test_array: TestArray,
}

fn other_routine(array: &mut TestArray, s: &mut TestStruct) -> (bool, bool) {
    array.set(0, UInt8::from_u64(99));
    s.u_val = UInt8::from_u64(77);
    (array.get(0).as_u64() == 99, s.u_val.as_u64() == 77)
}

fn other_routine_2(array: &mut TestArray) -> TestArray {
    let orig = array.copy();
    array.set(1, UInt8::from_u64(55));
    orig
}

fn mutate_tuple_items_and_reassign(
    arrays: &mut (TestArray, TestArray, TestArray),
    reassign: bool,
) {
    arrays.0.set(0, UInt8::from_u64(10));
    if reassign {
        let mut local = (arrays.0.copy(), arrays.1.copy(), arrays.2.copy());
        local.1.set(0, UInt8::from_u64(20));
    } else {
        arrays.1.set(0, UInt8::from_u64(20));
    }
}

#[approval]
pub fn approval() -> u64 {
    let mut my_array = TestArray::from((
        UInt8::from_u64(1),
        UInt8::from_u64(2),
        UInt8::from_u64(3),
        UInt8::from_u64(4),
    ));
    let mut my_struct = TestStruct {
        b_val: Bool::new(true),
        u_val: UInt8::from_u64(10),
        s_val_1: arc4::String::from_str("hello"),
        s_val_2: arc4::String::from_str("world"),
    };

    // Pass explicit copies: originals remain unchanged.
    let mut arr_copy = my_array.copy();
    let mut struct_copy = my_struct;
    let (ok1, ok2) = other_routine(&mut arr_copy, &mut struct_copy);
    avm_sdk::assert(ok1 && ok2);
    avm_sdk::assert(my_array.get(0).as_u64() == 1);
    avm_sdk::assert(my_struct.u_val.as_u64() == 10);

    // Pass by mutable reference: originals are mutated.
    let (ok3, ok4) = other_routine(&mut my_array, &mut my_struct);
    avm_sdk::assert(ok3 && ok4);
    avm_sdk::assert(my_array.get(0).as_u64() == 99);
    avm_sdk::assert(my_struct.u_val.as_u64() == 77);

    // Reassign return value vs discard return value.
    my_array = other_routine_2(&mut my_array);
    avm_sdk::assert(my_array.get(1).as_u64() == 2);
    let _ = other_routine_2(&mut my_array);
    avm_sdk::assert(my_array.get(1).as_u64() == 55);

    let mut tup = (my_array.copy(), my_array.copy(), my_array.copy());
    mutate_tuple_items_and_reassign(&mut tup, true);
    avm_sdk::assert(tup.0.get(0).as_u64() == 10);
    avm_sdk::assert(tup.1.get(0).as_u64() == 99);
    mutate_tuple_items_and_reassign(&mut tup, false);
    avm_sdk::assert(tup.1.get(0).as_u64() == 20);

    let nested = StructWithArray {
        test_array: my_array.copy(),
    };
    avm_sdk::assert(nested.test_array == my_array);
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
