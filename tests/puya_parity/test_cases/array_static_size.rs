#![no_std]

use avm_sdk::{
    Address, Array, GlobalState, ImmutableArray, ReferenceArray, StateBox, UInt512, arc4_struct,
    contract, method, ops, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct More {
    pub foo: u64,
    pub bar: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Xtra {
    pub a: u64,
    pub b: u64,
    pub c: Address,
    pub d: More,
    pub e: UInt512,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Point {
    pub x: u64,
    pub y: u64,
    pub other: Xtra,
}

#[contract]
pub struct StaticSizeContract {
    pub count: GlobalState<u64>,
}

#[contract]
impl StaticSizeContract {
    #[method]
    pub fn test_array(&mut self, x1: u64, y1: u64, x2: u64, y2: u64) -> u64 {
        self.count.set(0);
        let p0 = Point {
            x: 0,
            y: 0,
            other: self.xtra(),
        };
        let p1 = Point {
            x: x1,
            y: y1,
            other: self.xtra(),
        };
        let p2 = Point {
            x: x2,
            y: y2,
            other: self.xtra(),
        };
        let path = ReferenceArray::from((p0, p1, p2));
        let mut i = 0u64;
        while i < 3 {
            let pt = path.get(i);
            avm_sdk::assert(pt.other.b == i + 1);
            avm_sdk::assert(pt.other.d.foo == i + 2);
            avm_sdk::assert(pt.other.d.bar == (i + 1) * (i + 1));
            i += 1;
        }
        StateBox::<ImmutableArray<Point>>::new(b"a").set(path.freeze());
        path_length(path)
    }

    #[method(abi = "test_extend_from_tuple(((uint64,uint64),(uint64,uint64)))(uint64,uint64)[]")]
    pub fn test_extend_from_tuple(&self, some_more: (More, More)) -> ImmutableArray<More> {
        let mut arr = ReferenceArray::<More>::new();
        arr.push(some_more.0);
        arr.push(some_more.1);
        let last = arr.get_last();
        avm_sdk::assert(last == some_more.1);
        let result = arr.freeze();
        avm_sdk::assert(result.get_last() == last);
        result
    }

    #[method(abi = "test_extend_from_arc4_tuple(((uint64,uint64),(uint64,uint64)))(uint64,uint64)[]")]
    pub fn test_extend_from_arc4_tuple(&self, some_more: (More, More)) -> ImmutableArray<More> {
        let mut arr = ReferenceArray::<More>::new();
        arr.push(some_more.0);
        arr.push(some_more.1);
        arr.freeze()
    }

    #[method]
    pub fn test_bool_array(&self, length: u64) -> u64 {
        let mut arr = ReferenceArray::<bool>::new();
        avm_sdk::assert(arr.is_empty());

        let mut i = 1u64;
        while i < length + 1 {
            arr.push(i % 2 == 0);
            i += 1;
        }
        avm_sdk::assert(arr.len() == length);

        let mut arr2 = arr.copy();
        arr2.extend(arr);
        avm_sdk::assert(arr2.len() == length * 2);

        let mut count = 0u64;
        for val in arr {
            if val {
                count += 1;
            }
        }
        count
    }

    #[method]
    pub fn test_arc4_conversion(&self, length: u64) -> Array<u64> {
        let mut arr = ReferenceArray::<u64>::new();
        avm_sdk::assert(arr.is_empty());

        let mut i = 1u64;
        while i < length + 1 {
            arr.push(i);
            i += 1;
        }
        avm_sdk::assert(arr.len() == length);

        let mut count = 0u64;
        for val in arr {
            if val != 0 {
                count += 1;
            }
        }
        let _ = count;

        let mut arc4_arr = Array::<u64>::new();
        arc4_arr.extend_from_ref(arr);
        arc4_arr
    }

    #[method]
    pub fn sum_array(&self, arc4_arr: Array<u64>) -> u64 {
        let mut arr = ReferenceArray::<u64>::new();
        arr.extend_from_array(arc4_arr);
        let mut total = 0u64;
        for item in arr {
            total += item;
        }
        total
    }

    #[method]
    pub fn test_arc4_bool(&self) -> ImmutableArray<bool> {
        let eq = tx::sender() == tx::receiver();
        let ne = tx::sender() != tx::receiver();
        let mut arr = ReferenceArray::<bool>::new();
        arr.push(eq);
        arr.push(ne);

        let mut dyn_arr = Array::<bool>::new();
        dyn_arr.extend_from_ref(arr);
        avm_sdk::assert(dyn_arr.len() == 2);
        avm_sdk::assert(dyn_arr.as_bytes().len() == 3);
        avm_sdk::assert(dyn_arr.get(0) == eq);
        avm_sdk::assert(dyn_arr.get(1) == ne);

        let mut arr2 = arr.copy();
        for b in dyn_arr {
            arr2.push(b);
        }
        avm_sdk::assert(arr2.len() == 4);
        avm_sdk::assert(arr2.get(0) == eq);
        avm_sdk::assert(arr2.get(1) == ne);
        avm_sdk::assert(arr2.get(2) == eq);
        avm_sdk::assert(arr2.get(3) == ne);

        arr.freeze()
    }

    fn xtra(&mut self) -> Xtra {
        let c = self.count.get() + 1;
        self.count.set(c);
        Xtra {
            a: tx::num_app_args(),
            b: c,
            c: tx::sender(),
            d: self.more(),
            e: UInt512::from_u64(c),
        }
    }

    #[inline(never)]
    fn more(&self) -> More {
        let c = self.count.get();
        More {
            foo: c + 1,
            bar: c * c,
        }
    }
}

fn path_length(path: ReferenceArray<Point>) -> u64 {
    let last_point = path.get(0);
    let mut length = 0u64;
    let mut idx = 1u64;
    let n = path.len();
    while idx < n {
        let point = path.get(idx);
        let dx = if point.x < last_point.x {
            last_point.x - point.x
        } else {
            point.x - last_point.x
        };
        let dy = if point.y < last_point.y {
            last_point.y - point.y
        } else {
            point.y - last_point.y
        };
        length += ops::sqrt(dx * dx + dy * dy);
        idx += 1;
    }
    length
}
