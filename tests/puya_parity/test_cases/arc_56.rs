#![no_std]

use puya_sdk::arc4::{self, Address, DynamicBytes, UInt8, UInt64};
use puya_sdk::{
    BoxMap, Bytes, DynamicArray, GlobalState, LocalState, StateBox, StaticArray, String,
    arc4_struct, assert, bare, contract, event, method,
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

    #[method]
    pub fn struct_arg(&self, arg: TopLevelStruct, shared: SharedStruct) -> u64 {
        assert(arg.shared == shared);
        42
    }

    #[method(
        readonly = true
    )]
    pub fn struct_return(&self, arg: TopLevelStruct) -> SharedStruct {
        let e = echo(arg.shared);
        assert(arg.shared == e);
        e
    }

    #[method(
        name = "emits_error",
        readonly = true
    )]
    pub fn errors(&self, arg: TopLevelStruct) {
        assert(arg.a.as_bytes() == UInt8::from_u64(0).as_bytes());
    }

    #[method(events = ["SharedStruct"])]
    pub fn emitter(&self) {
        arc4::emit(SharedStruct {
            foo: DynamicBytes::from_slice(b"hello1"),
            bar: UInt8::from_u64(42),
        });
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Anonymous>(),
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
                puya_sdk::intrinsics::arc28_event_selector::<Anonymous2>(),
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
        assert(a.to_bool());
        assert(b > 0);
        assert(!c.is_empty());
        assert(d.x.to_bool() || d.y.to_bool());
        assert(e.0 > 0 || !e.1.is_empty());
        assert(f.get(0) == arc4::String::from_str("hi"));
        assert(g.len() == 2);
        assert(h == 42);
        assert(i == 1234);
    }
}

#[allow(dead_code, non_camel_case_types)]
struct Anonymous {
    f0: String,
    f1: (DynamicBytes, u8),
}

#[allow(dead_code, non_camel_case_types)]
struct Anonymous2 {
    f0: (u64, u64),
    f1: (DynamicBytes, u8),
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
