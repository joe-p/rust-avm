#![no_std]

use puya_sdk::arc4::{self, UInt64};
use puya_sdk::{Address, String, contract, event, method};

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Swapped {
    pub sender: Address,
    pub receiver: Address,
    pub in_amount: UInt64,
    pub out_amount: UInt64,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NativeStruct {
    pub count: u64,
    pub message: String,
}

#[contract]
pub struct EventsContract;

#[contract]
impl EventsContract {
    #[method(events = ["Swapped", "NativeStruct"])]
    pub fn swap_emit_struct(
        &self,
        sender: Address,
        receiver: Address,
        in_amount: u64,
        out_amount: u64,
    ) {
        arc4::emit(Swapped {
            sender,
            receiver,
            in_amount: UInt64::from_u64(in_amount),
            out_amount: UInt64::from_u64(out_amount),
        });
        arc4::emit(NativeStruct {
            count: 1,
            message: String::from_str("payment received"),
        });
    }

    #[method]
    pub fn transfer_emit_signature(&self, sender: Address, receiver: Address, amount: u64) {
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Transfer>(),
            (sender, receiver, UInt64::from_u64(amount)),
        );
    }

    #[method]
    pub fn mint_emit_by_name(&self, recipient: Address, amount: u64) {
        arc4::emit_raw(
            puya_sdk::intrinsics::arc28_event_selector::<Mint>(),
            (recipient, UInt64::from_u64(amount)),
        );
    }
}

#[allow(dead_code, non_camel_case_types)]
struct Transfer {
    f0: Address,
    f1: Address,
    f2: u64,
}

#[allow(dead_code, non_camel_case_types)]
struct Mint {
    f0: Address,
    f1: u64,
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
