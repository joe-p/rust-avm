#![no_std]

use avm_sdk::arc4::{self, Byte, UInt16, UInt64};
use avm_sdk::{Bytes, DynamicArray, StaticArray, arc4_struct, contract, method};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StaticStruct {
    pub a: UInt64,
    pub b: StaticArray<Byte, 2>,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct DynamicStruct {
    pub a: arc4::String,
    pub b: arc4::String,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MixedSingleStruct {
    pub a: UInt64,
    pub b: arc4::String,
    pub c: UInt64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MixedMultipleStruct {
    pub a: UInt64,
    pub b: arc4::String,
    pub c: UInt64,
    pub d: DynamicArray<UInt16>,
    pub e: UInt64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NestedDynamicStruct {
    pub one: StaticStruct,
    pub two: DynamicStruct,
    pub three: StaticStruct,
    pub four: MixedMultipleStruct,
    pub five: DynamicStruct,
}

#[contract]
pub struct DynamicArrayContract;

#[contract]
impl DynamicArrayContract {
    #[method]
    pub fn test_static_elements(&self) {
        let mut arr = DynamicArray::from((
            StaticStruct {
                a: UInt64::from_u64(1),
                b: StaticArray::from((Byte::from_u64(2), Byte::from_u64(3))),
            },
            StaticStruct {
                a: UInt64::from_u64(4),
                b: StaticArray::from((Byte::from_u64(5), Byte::from_u64(6))),
            },
        ));
        arr.set(
            1,
            StaticStruct {
                a: UInt64::from_u64(7),
                b: StaticArray::from((Byte::from_u64(8), Byte::from_u64(9))),
            },
        );
        avm_sdk::log(arr.as_bytes());
        avm_sdk::log(arr.get(0).to_bytes());
        avm_sdk::log(arr.get(1).to_bytes());
        let p1 = arr.pop();
        let p2 = arr.pop();
        avm_sdk::assert(p1.a == UInt64::from_u64(7));
        avm_sdk::assert(p2.a == UInt64::from_u64(1));
        avm_sdk::assert(arr.is_empty());
    }

    #[method]
    pub fn test_dynamic_elements(&self) {
        let mut arr = DynamicArray::from((
            DynamicStruct {
                a: arc4::String::from_str("hello"),
                b: arc4::String::from_str("world"),
            },
            DynamicStruct {
                a: arc4::String::from_str("foo"),
                b: arc4::String::from_str("bar"),
            },
        ));
        arr.append(DynamicStruct {
            a: arc4::String::from_str("baz"),
            b: arc4::String::from_str("qux"),
        });
        arr.set(
            1,
            DynamicStruct {
                a: arc4::String::from_str("replaced"),
                b: arc4::String::from_str("value"),
            },
        );
        avm_sdk::log(arr.as_bytes());
        let _ = arr.pop();
        avm_sdk::log(arr.as_bytes());
        let _ = arr.pop();
        avm_sdk::log(arr.as_bytes());
        let _ = arr.pop();
        avm_sdk::assert(arr.as_bytes() == Bytes::from_slice(&[0, 0]));
    }

    #[method]
    pub fn test_mixed_single_dynamic_elements(&self) {
        let mut arr = DynamicArray::<MixedSingleStruct>::new();
        arr.append(MixedSingleStruct {
            a: UInt64::from_u64(1),
            b: arc4::String::from_str("first"),
            c: UInt64::from_u64(2),
        });
        arr.append(MixedSingleStruct {
            a: UInt64::from_u64(3),
            b: arc4::String::from_str("second"),
            c: UInt64::from_u64(4),
        });
        arr.set(
            0,
            MixedSingleStruct {
                a: UInt64::from_u64(10),
                b: arc4::String::from_str("updated"),
                c: UInt64::from_u64(20),
            },
        );
        let copy = arr.copy();
        arr.extend(copy);
        avm_sdk::assert(arr.len() == 4);
        avm_sdk::assert(arr.get_neg(1).a == UInt64::from_u64(3));
        avm_sdk::assert(arr.get_neg(2).a == UInt64::from_u64(10));
        let _ = arr.pop();
        let _ = arr.pop();
        avm_sdk::assert(arr.len() == 2);
    }

    #[method]
    pub fn test_mixed_multiple_dynamic_elements(&self) {
        let mut arr = DynamicArray::from((
            MixedMultipleStruct {
                a: UInt64::from_u64(1),
                b: arc4::String::from_str("a"),
                c: UInt64::from_u64(2),
                d: DynamicArray::from((UInt16::from_u64(10), UInt16::from_u64(20))),
                e: UInt64::from_u64(3),
            },
            MixedMultipleStruct {
                a: UInt64::from_u64(4),
                b: arc4::String::from_str("bb"),
                c: UInt64::from_u64(5),
                d: DynamicArray::from((UInt16::from_u64(30),)),
                e: UInt64::from_u64(6),
            },
        ));
        arr.set(
            1,
            MixedMultipleStruct {
                a: UInt64::from_u64(7),
                b: arc4::String::from_str("longer_string"),
                c: UInt64::from_u64(8),
                d: DynamicArray::from((
                    UInt16::from_u64(40),
                    UInt16::from_u64(50),
                    UInt16::from_u64(60),
                )),
                e: UInt64::from_u64(9),
            },
        );
        avm_sdk::log(arr.as_bytes());
        let p1 = arr.pop();
        let p2 = arr.pop();
        avm_sdk::assert(p1.e == UInt64::from_u64(9));
        avm_sdk::assert(p2.e == UInt64::from_u64(3));
    }

    #[method]
    pub fn test_nested_struct_replacement(&self) {
        let one = StaticStruct {
            a: UInt64::from_u64(1),
            b: StaticArray::from((Byte::from_u64(1), Byte::from_u64(2))),
        };
        let two = DynamicStruct {
            a: arc4::String::from_str("hello"),
            b: arc4::String::from_str("world"),
        };
        let four = MixedMultipleStruct {
            a: UInt64::from_u64(10),
            b: arc4::String::from_str("mid"),
            c: UInt64::from_u64(20),
            d: DynamicArray::from((UInt16::from_u64(1), UInt16::from_u64(2))),
            e: UInt64::from_u64(30),
        };
        let mut s2 = NestedDynamicStruct {
            one,
            two: DynamicStruct {
                a: arc4::String::from_str("old"),
                b: arc4::String::from_str("val"),
            },
            three: one,
            four,
            five: two,
        };
        s2.two = two;
        let expected = NestedDynamicStruct {
            one,
            two,
            three: one,
            four,
            five: two,
        };
        avm_sdk::assert(s2.to_bytes() == expected.to_bytes());
    }

    #[method]
    pub fn test_nested_tuple_modification(&self) {
        let one = StaticStruct {
            a: UInt64::from_u64(1),
            b: StaticArray::from((Byte::from_u64(1), Byte::from_u64(2))),
        };
        let two = DynamicStruct {
            a: arc4::String::from_str("hello"),
            b: arc4::String::from_str("world"),
        };
        let four = MixedMultipleStruct {
            a: UInt64::from_u64(10),
            b: arc4::String::from_str("mid"),
            c: UInt64::from_u64(20),
            d: DynamicArray::from((UInt16::from_u64(1), UInt16::from_u64(2))),
            e: UInt64::from_u64(30),
        };
        let mut tup2 = (one, two, one, four, two);
        let popped = tup2.3.d.pop();
        avm_sdk::assert(popped == UInt16::from_u64(2));
        let expected = (
            one,
            two,
            one,
            MixedMultipleStruct {
                d: DynamicArray::from((UInt16::from_u64(1),)),
                ..four
            },
            two,
        );
        avm_sdk::assert(arc4::encode(tup2) == arc4::encode(expected));
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
