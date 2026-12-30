#![no_std]

use puya_sdk::arc4::{self, BigUFixed, UFixed, UInt64};
use puya_sdk::{contract, event, method};

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Swapped {
    pub a: UInt64,
    pub b: UInt64,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NativeSwapped {
    pub a: u64,
    pub b: u64,
}

#[contract]
pub struct EventEmitter;

#[contract]
impl EventEmitter {
    #[method(events = ["Swapped"])]
    pub fn emit_swapped(&self, a: UInt64, b: UInt64) {
        arc4::emit(Swapped { a: b, b: a });
        arc4::emit_raw(<Swapped as arc4::Arc28Event>::event_selector(), (b, a));
        arc4::emit_raw(<Swapped as arc4::Arc28Event>::event_selector(), (b, a));
    }

    #[method(events = ["NativeSwapped"])]
    pub fn emit_native_swapped(&self, a: u64, b: u64) {
        arc4::emit(NativeSwapped { a: b, b: a });
    }

    #[method]
    pub fn emit_ufixed(&self, a: BigUFixed<256, 16>, b: UFixed<64, 2>) {
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<AnEvent>(),
            (a, b),
        );
    }
}

#[allow(dead_code, non_camel_case_types)]
struct AnEvent {
    a: BigUFixed<256, 16>,
    b: UFixed<64, 2>,
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
