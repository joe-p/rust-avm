#![no_std]

use puya_sdk::arc4::{self, UInt8, UInt64};
use puya_sdk::{Bytes, DynamicArray, String, contract, event, method};

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Swapped {
    pub a: UInt8,
    pub b: UInt8,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SwappedArc4 {
    pub a: UInt8,
    pub b: UInt8,
}

#[contract]
pub struct EventEmitter;

#[contract]
impl EventEmitter {
    #[method(events = ["Swapped", "SwappedArc4"])]
    pub fn emit_swapped(&self, a: UInt8, b: UInt8) {
        arc4::emit(Swapped { a: b, b: a });
        arc4::emit(Swapped { a: b, b: a });
        arc4::emit(SwappedArc4 { a: b, b: a });
        arc4::emit_raw(puya_sdk::intrinsics::arc28_event_selector::<Swapped4>(), (b, a));
        arc4::emit_raw(puya_sdk::intrinsics::arc28_event_selector::<Swapped5>(), (b, a));
        arc4::emit_raw(puya_sdk::intrinsics::arc28_event_selector::<Swapped6>(), ((b, a), a));
        arc4::emit_raw(puya_sdk::intrinsics::arc28_event_selector::<Swapped6>(), ((b, a), a));
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Swapped7>(),
            (DynamicArray::from((b, a)), a),
        );
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Swapped8>(),
            (((b, a),), a),
        );
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Swapped9>(),
            (DynamicArray::from((DynamicArray::from((b, a)),)), a),
        );
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Swapped10>(),
            (DynamicArray::from(((b, a),)), a),
        );
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Swapped11>(),
            ((DynamicArray::from((b, a)),), a),
        );
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Swapped12>(),
            (
                DynamicArray::from((UInt64::from_u64(b.as_u64()), UInt64::from_u64(a.as_u64()))),
                UInt64::from_u64(a.as_u64()),
            ),
        );
    }

    #[method]
    pub fn emit_custom(&self, arg0: String, arg1: bool) {
        arc4::emit_raw(puya_sdk::intrinsics::arc28_event_selector::<Custom>(), (arg0, arg1));
        arc4::emit_raw(puya_sdk::intrinsics::arc28_event_selector::<Custom>(), (arg0, arg1));
    }

    #[method]
    pub fn emit_dynamic_bytes(&self, x: Bytes, y: Bytes) {
        arc4::emit_raw(puya_sdk::intrinsics::arc28_event_selector::<DB>(), (x, y));
    }
}


#[allow(dead_code, non_camel_case_types)]
struct Swapped4 { f0: u8, f1: u8 }

#[allow(dead_code, non_camel_case_types)]
struct Swapped5 { f0: u8, f1: u8 }

#[allow(dead_code, non_camel_case_types)]
struct Swapped6 { f0: (u8, u8), f1: u8 }

#[allow(dead_code, non_camel_case_types)]
struct Swapped7 { f0: DynamicArray<u8>, f1: u8 }

#[allow(dead_code, non_camel_case_types)]
struct Swapped8 { f0: ((u8, u8),), f1: u8 }

#[allow(dead_code, non_camel_case_types)]
struct Swapped9 { f0: DynamicArray<DynamicArray<u8>>, f1: u8 }

#[allow(dead_code, non_camel_case_types)]
struct Swapped10 { f0: DynamicArray<(u8, u8)>, f1: u8 }

#[allow(dead_code, non_camel_case_types)]
struct Swapped11 { f0: (DynamicArray<u8>,), f1: u8 }

#[allow(dead_code, non_camel_case_types)]
struct Swapped12 { f0: DynamicArray<u64>, f1: u64 }

#[allow(dead_code, non_camel_case_types)]
struct Custom { f0: puya_sdk::String, f1: bool }

#[allow(dead_code, non_camel_case_types)]
struct DB { f0: puya_sdk::Bytes, f1: puya_sdk::Bytes }

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
