#![no_std]

use avm_sdk::arc4::{self, Address, DynamicBytes, UInt8, UInt64};
use avm_sdk::{
    BoxMap, Bytes, DynamicArray, GlobalState, LocalState, StateBox, StaticArray, String,
    arc4_struct, bare, contract, event, method,
};

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SharedStruct {
    pub foo: DynamicBytes,
    pub bar: UInt8,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EventOnly {
    pub x: UInt64,
    pub y: UInt64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TopLevelStruct {
    pub a: UInt64,
    pub b: arc4::String,
    pub shared: SharedStruct,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StateStruct {
    pub a: UInt64,
    pub b: arc4::String,
}

fn echo(s: SharedStruct) -> SharedStruct {
    s
}

#[contract]
pub struct Contract {
    pub g_struct: GlobalState<StateStruct>,
    #[state(key = "gu")]
    pub g_uint64: GlobalState<u64>,
    #[state(key = "ga")]
    pub g_address: GlobalState<Address>,
    pub l_struct: LocalState<StateStruct>,
    #[state(key = "lu")]
    pub l_uint64: LocalState<u64>,
    #[state(key = "la")]
    pub l_address: LocalState<Address>,
    pub b_struct: StateBox<StateStruct>,
    #[state(key = "bu")]
    pub b_uint64: StateBox<u64>,
    #[state(key = "ba")]
    pub b_address: StateBox<Address>,
    pub box_ref: StateBox<Bytes>,
    #[state(key = "br")]
    pub box_ref2: StateBox<Bytes>,
    pub box_map_struct: BoxMap<StateStruct, SharedStruct>,
    #[state(prefix = "bmu")]
    pub box_map_uint64: BoxMap<u64, SharedStruct>,
    #[state(prefix = "bma")]
    pub box_map_address: BoxMap<Address, SharedStruct>,
}

#[contract]
impl Contract {
    #[bare(create = "allow", allow_actions = ["NoOp", "OptIn"])]
    pub fn bare_create(&self) {}

    #[method(create = "allow", allow_actions = ["NoOp", "OptIn"])]
    pub fn create(&self) {}

    #[bare(create = "require", allow_actions = ["DeleteApplication"])]
    pub fn transient(&self) {}

    #[method(abi = "struct_arg((uint64,string,(byte[],uint8)),(byte[],uint8))uint64")]
    pub fn struct_arg(&self, arg: TopLevelStruct, shared: SharedStruct) -> u64 {
        avm_sdk::assert(arg.shared == shared);
        42
    }

    #[method(
        readonly = true,
        abi = "struct_return((uint64,string,(byte[],uint8)))(byte[],uint8)"
    )]
    pub fn struct_return(&self, arg: TopLevelStruct) -> SharedStruct {
        let e = echo(arg.shared);
        avm_sdk::assert(arg.shared == e);
        e
    }

    #[method(
        name = "emits_error",
        readonly = true,
        abi = "emits_error((uint64,string,(byte[],uint8)))void"
    )]
    pub fn errors(&self, arg: TopLevelStruct) {
        avm_sdk::assert(arg.a.as_bytes() == UInt8::from_u64(0).as_bytes());
    }

    #[method(events = ["SharedStruct"])]
    pub fn emitter(&self) {
        arc4::emit(SharedStruct {
            foo: DynamicBytes::from_slice(b"hello1"),
            bar: UInt8::from_u64(42),
        });
        arc4::emit_raw(
            avm_sdk::selector!("Anonymous(string,(byte[],uint8))"),
            (
                String::from_str("hello"),
                SharedStruct {
                    foo: DynamicBytes::from_slice(b"hello2"),
                    bar: UInt8::from_u64(42),
                },
            ),
        );
    }

    #[method(events = ["EventOnly", "SharedStruct"])]
    pub fn conditional_emit(&self, should_emit: bool) {
        if should_emit {
            arc4::emit_raw(
                avm_sdk::selector!("Anonymous2((uint64,uint64),(byte[],uint8))"),
                (
                    EventOnly {
                        x: UInt64::from_u64(42),
                        y: UInt64::from_u64(43),
                    },
                    SharedStruct {
                        foo: DynamicBytes::from_slice(b"hello3"),
                        bar: UInt8::from_u64(42),
                    },
                ),
            );
        }
    }

    #[method(
        abi = "with_constant_defaults(uint64,uint64,byte[],(uint64,uint64),(uint64,string),string[2],string[],uint64,uint64)void",
        default_args(
            a = "literal:123",
            b = "literal:234",
            c = "literal:MTIz",
            h = "literal:42",
            i = "literal:1234"
        )
    )]
    #[allow(clippy::too_many_arguments)]
    pub fn with_constant_defaults(
        &self,
        a: UInt64,
        b: u64,
        c: Bytes,
        d: EventOnly,
        e: (u64, String),
        f: StaticArray<arc4::String, 2>,
        g: DynamicArray<arc4::String>,
        h: u64,
        i: u64,
    ) {
        avm_sdk::assert(a.to_bool());
        avm_sdk::assert(b > 0);
        avm_sdk::assert(!c.is_empty());
        avm_sdk::assert(d.x.to_bool() || d.y.to_bool());
        avm_sdk::assert(e.0 > 0 || !e.1.is_empty());
        avm_sdk::assert(f.get(0) == arc4::String::from_str("hi"));
        avm_sdk::assert(g.len() == 2);
        avm_sdk::assert(h == 42);
        avm_sdk::assert(i == 1234);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
