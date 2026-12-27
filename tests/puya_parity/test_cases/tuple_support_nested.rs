#![no_std]

use avm_sdk::{
    Address, Array, BoxMap, Bytes, GlobalState, ImmutableArray, LocalState, String, arc4_struct,
    contract, log_val, method, ops, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SimpleTup {
    pub a: u64,
    pub b: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Child {
    pub a: u64,
    pub b: Bytes,
    pub c: String,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Parent {
    pub foo: u64,
    pub foo_arc: u64,
    pub child: Child,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ParentWithList {
    pub parent: Parent,
    pub children: ImmutableArray<Child>,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TupleWithMutable {
    pub arr: Array<u64>,
    pub child: Child,
}

#[contract]
pub struct NestedTuples {
    pub build_nested_call_count: GlobalState<u64>,
    #[state(prefix = "box")]
    pub box_map: BoxMap<SimpleTup, SimpleTup>,
    pub twm: GlobalState<TupleWithMutable>,
    pub pwl: GlobalState<ParentWithList>,
}

#[contract]
impl NestedTuples {
    #[method(abi = "store_tuple(((uint64,uint64,(uint64,byte[],string)),(uint64,byte[],string)[]))void")]
    pub fn store_tuple(&mut self, pwl: ParentWithList) {
        self.pwl.set(pwl);
    }

    #[method(abi = "load_tuple()((uint64,uint64,(uint64,byte[],string)),(uint64,byte[],string)[])")]
    pub fn load_tuple(&self) -> ParentWithList {
        self.pwl.get()
    }

    #[method(abi = "store_tuple_in_box((uint64,uint64))void")]
    pub fn store_tuple_in_box(&mut self, key: SimpleTup) {
        self.box_map.set(
            key,
            SimpleTup {
                a: key.a,
                b: key.b + 1,
            },
        );
    }

    #[method(abi = "is_tuple_in_box((uint64,uint64))bool")]
    pub fn is_tuple_in_box(&self, key: SimpleTup) -> bool {
        self.box_map.exists(key)
    }

    #[method(abi = "load_tuple_from_box((uint64,uint64))(uint64,uint64)")]
    pub fn load_tuple_from_box(&self, key: SimpleTup) -> SimpleTup {
        self.box_map.get(key)
    }

    #[method(abi = "maybe_load_tuple_from_box((uint64,uint64))((uint64,uint64),bool)")]
    pub fn maybe_load_tuple_from_box(&self, key: SimpleTup) -> (SimpleTup, bool) {
        self.box_map.try_get(key)
    }

    #[method(abi = "load_tuple_from_box_or_default((uint64,uint64))(uint64,uint64)")]
    pub fn load_tuple_from_box_or_default(&self, key: SimpleTup) -> SimpleTup {
        self.box_map.get_or(key, simple_tup(4, 2))
    }

    #[method(abi = "load_tuple_from_local_state_or_default(string)(uint64,uint64)")]
    pub fn load_tuple_from_local_state_or_default(&self, key: String) -> SimpleTup {
        let local = LocalState::<SimpleTup>::from_bytes_key(echo(key).as_bytes());
        let sender = get_sender_inefficiently();
        let def = simple_tup(4, 2);
        local.get_or(sender, def)
    }

    #[method(abi = "mutate_local_tuple()(uint64[],(uint64,byte[],string))")]
    pub fn mutate_local_tuple(&self) -> TupleWithMutable {
        let mut twm = TupleWithMutable {
            arr: Array::from((0u64,)),
            child: Child {
                a: 0,
                b: Bytes::empty(),
                c: String::empty(),
            },
        };
        twm.arr.push(1);
        twm.arr.push(2);
        let mut i = 0u64;
        while i < 3 {
            avm_sdk::assert(twm.arr.get(i) == i);
            i += 1;
        }
        twm
    }

    #[method]
    pub fn mutate_tuple_in_storage_currently_supported_method(&mut self) {
        let mut twm = self.twm.get();
        let mut arr2 = twm.arr.copy();
        arr2.push(1);
        twm.arr = arr2;
        self.twm.set(twm);
    }

    #[method]
    pub fn run_tests(&mut self) -> bool {
        let x = (String::from_str("Hi"), String::from_str("There"));
        avm_sdk::assert(test_swap(x) == (String::from_str("There"), String::from_str("Hi")));
        let y = (1u64, x);
        let z = (0u64, 2u64, y);
        let z2 = z.2;
        let z2_1 = z2.1;
        let (_x, z2_1_1) = z2_1;
        avm_sdk::assert(z2_1_1 == String::from_str("There"));

        let (a, b, (c, d, (e,))) = test_rearrange(x.0, z, x.1);
        avm_sdk::assert((a, b) == (String::from_str("Hi"), 0u64));
        avm_sdk::assert((c, d) == (2u64, 1u64));
        avm_sdk::assert(e == String::from_str("There"));

        test_intrinsics(1, 2);
        test_nested_slicing();
        test_nested_singles(1, true);
        test_nested_singles(1, false);
        test_nested_mutation();
        avm_sdk::assert(z.2 == y);
        test_nested_iteration();
        self.test_single_evaluation_nested();
        true
    }

    #[method]
    pub fn nested_tuple_params(
        &self,
        args: (String, (Bytes, (u64,))),
    ) -> (Bytes, (String, u64)) {
        let (s, (b, (u,))) = args;
        (b, (s, u))
    }

    #[method(abi = "named_tuple((uint64,byte[],string))(uint64,byte[],string)")]
    pub fn named_tuple(&self, args: Child) -> Child {
        Child {
            a: args.a,
            b: args.b,
            c: args.c,
        }
    }

    #[method(abi = "nested_named_tuple_params((uint64,uint64,(uint64,byte[],string)))(uint64,uint64,(uint64,byte[],string))")]
    pub fn nested_named_tuple_params(&self, args: Parent) -> Parent {
        Parent {
            foo: args.foo,
            foo_arc: args.foo_arc,
            child: Child {
                a: args.child.a,
                b: args.child.b,
                c: args.child.c,
            },
        }
    }

    fn build_nested(&mut self) -> ((String, u64), Bytes) {
        self.build_nested_call_count
            .set(self.build_nested_call_count.get() + 1);
        ((String::from_str("hi"), 1), Bytes::from_slice(b"hmmm"))
    }

    fn test_single_evaluation_nested(&mut self) {
        self.build_nested_call_count.set(0);
        let result = self.build_nested();
        avm_sdk::assert((result.0).0 == String::from_str("hi"));
        avm_sdk::assert(self.build_nested_call_count.get() == 1);
    }
}

#[inline(never)]
fn get_sender_inefficiently() -> Address {
    log_val(Bytes::from_slice(b"Order is important"));
    tx::sender()
}

#[inline(never)]
fn simple_tup(a: u64, b: u64) -> SimpleTup {
    log_val(Bytes::from_slice(b"I'm just a simple tup"));
    SimpleTup { a, b }
}

#[inline(never)]
fn echo(s: String) -> String {
    log_val(Bytes::from_slice(b"Is there an echo in here?"));
    s
}

fn test_rearrange(
    _a: String,
    args: (u64, u64, (u64, (String, String))),
    _b: String,
) -> (String, u64, (u64, u64, (String,))) {
    let (a, b, (c, (d, e))) = args;
    (d, a, (b, c, (e,)))
}

fn test_swap(args: (String, String)) -> (String, String) {
    (args.1, args.0)
}

fn test_intrinsics(num1: u64, num2: u64) {
    let nt = (1u64, ops::addw(num1, num2), 42u64);
    avm_sdk::assert(nt.0 == 1);
    avm_sdk::assert(nt.2 == 42);
    avm_sdk::assert(nt.1 == (0, num1 + num2));
    avm_sdk::assert(((nt.1).0,) == (0,));
    avm_sdk::assert(((nt.1).1,) == (num1 + num2,));
    let ((x, y),) = (nt.1,);
    avm_sdk::assert(x == 0);
    avm_sdk::assert(y == num1 + num2);
}

fn test_nested_slicing() {
    let nt = (
        1u64,
        2u64,
        (3u64, (String::from_str("a"), String::from_str("b")), 4u64),
        5u64,
        6u64,
    );
    let (a, b, c) = (nt.1, nt.2, nt.3);
    avm_sdk::assert(b.2 == 4);
    avm_sdk::assert(((a, c),) == ((2, 5),));
    avm_sdk::assert(b.1 == (String::from_str("a"), String::from_str("b")));
}

fn test_nested_singles(one: u64, reassign: bool) {
    let mut s = ((0u64,), (one,), (2u64,));
    avm_sdk::assert((s.0).0 == 0);
    avm_sdk::assert(s.0 == (0,));
    avm_sdk::assert((s.1).0 == 1);
    avm_sdk::assert(s.1 == (one,));
    avm_sdk::assert((s.2).0 == 2);
    avm_sdk::assert(s.2 == (2,));
    let t = s.1;
    if reassign {
        s = ((3u64,), (4u64,), (5u64,));
    }
    avm_sdk::assert((s.0).0 == if reassign { 3 } else { 0 });
    let (tmp,) = s.2;
    avm_sdk::assert(tmp == if reassign { 5 } else { 2 });
    avm_sdk::assert(t == (one,));

    let (_s0, (mut s1,), _s2) = s;
    s1 += one;
    avm_sdk::assert(s1 == if reassign { 5 } else { 2 });
    avm_sdk::assert((s.1).0 == if reassign { 4 } else { 1 });
}

fn test_nested_mutation() {
    let mut x = ((Array::from((0u64,)),),);
    (x.0).0.push(1);
    avm_sdk::assert((x.0).0.len() == 2);
}

fn test_nested_iteration() {
    let x = 1u64;
    let y = 2u64;
    let mut total = 0u64;

    let items = ((x, y), (y, x), (x, x), (y, y));
    total += (items.0).0 + (items.0).1;
    total += (items.1).0 + (items.1).1;
    total += (items.2).0 + (items.2).1;
    total += (items.3).0 + (items.3).1;

    total += (items.0).0 + (items.0).1;
    total += (items.1).0 + (items.1).1;
    total += (items.2).0 + (items.2).1;
    total += (items.3).0 + (items.3).1;

    avm_sdk::assert(total / 8 == 3);
}
