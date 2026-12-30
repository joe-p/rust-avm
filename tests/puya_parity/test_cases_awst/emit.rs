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
        arc4::emit_raw(puya_sdk::selector!("Swapped4(uint8,uint8)"), (b, a));
        arc4::emit_raw(puya_sdk::selector!("Swapped5(uint8,uint8)"), (b, a));
        arc4::emit_raw(puya_sdk::selector!("Swapped6((uint8,uint8),uint8)"), ((b, a), a));
        arc4::emit_raw(puya_sdk::selector!("Swapped6((uint8,uint8),uint8)"), ((b, a), a));
        arc4::emit_raw(
            puya_sdk::selector!("Swapped7(uint8[],uint8)"),
            (DynamicArray::from((b, a)), a),
        );
        arc4::emit_raw(
            puya_sdk::selector!("Swapped8(((uint8,uint8)),uint8)"),
            (((b, a),), a),
        );
        arc4::emit_raw(
            puya_sdk::selector!("Swapped9(uint8[][],uint8)"),
            (DynamicArray::from((DynamicArray::from((b, a)),)), a),
        );
        arc4::emit_raw(
            puya_sdk::selector!("Swapped10((uint8,uint8)[],uint8)"),
            (DynamicArray::from(((b, a),)), a),
        );
        arc4::emit_raw(
            puya_sdk::selector!("Swapped11((uint8[]),uint8)"),
            ((DynamicArray::from((b, a)),), a),
        );
        arc4::emit_raw(
            puya_sdk::selector!("Swapped12(uint64[],uint64)"),
            (
                DynamicArray::from((UInt64::from_u64(b.as_u64()), UInt64::from_u64(a.as_u64()))),
                UInt64::from_u64(a.as_u64()),
            ),
        );
    }

    #[method]
    pub fn emit_custom(&self, arg0: String, arg1: bool) {
        arc4::emit_raw(puya_sdk::selector!("Custom(string,bool)"), (arg0, arg1));
        arc4::emit_raw(puya_sdk::selector!("Custom(string,bool)"), (arg0, arg1));
    }

    #[method]
    pub fn emit_dynamic_bytes(&self, x: Bytes, y: Bytes) {
        arc4::emit_raw(puya_sdk::selector!("DB(byte[],byte[])"), (x, y));
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
