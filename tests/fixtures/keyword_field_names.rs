#![no_std]

//! Regression fixture for Rust-keyword field names in ARC-4 structs, events, and contract
//! storage. Raw identifiers such as `r#type` must generate valid Rust code (`offset_type`,
//! `field_type`, struct literals) while preserving canonical ARC-56/ABI field names (`type`).

use avm_sdk::{GlobalState, String, arc4, arc4_struct, contract, event, packed};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct KeywordFields {
    pub r#type: u8,
    pub r#ref: arc4::UInt8,
    pub r#match: bool,
    pub label: String,
    pub value: u64,
}

#[packed]
#[derive(Copy, Clone)]
pub struct PackedKeyword {
    pub r#type: u8,
    pub value: u64,
}

#[event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct KeywordEvent {
    pub r#type: u8,
    pub amount: u64,
}

#[contract]
pub struct KeywordContract {
    // No explicit `#[state(key = ...)]`: the default key must also normalize to `"type"`.
    pub r#type: GlobalState<u8>,
    #[state(key = "ref")]
    pub r#ref: GlobalState<arc4::UInt8>,
}

#[contract]
impl KeywordContract {
    #[method]
    pub fn bump(&self, value: KeywordFields) -> KeywordFields {
        let mut out = value;
        out.r#type = out.r#type + 1;
        out.r#ref = arc4::UInt8::from_u64(out.r#type as u64);
        out.r#match = !out.r#match;
        out
    }

    #[method]
    pub fn offsets(&self) -> u64 {
        KeywordFields::offset_type
            + KeywordFields::offset_ref
            + KeywordFields::offset_match
            + KeywordFields::offset_label
            + KeywordFields::offset_value
    }

    #[method]
    pub fn get_type(&self) -> u8 {
        self.r#type.value()
    }

    #[method]
    pub fn set_type(&self, r#type: u8) {
        self.r#type.set(r#type);
    }

    #[method(events = ["KeywordEvent"])]
    pub fn emit_keyword(&self) {
        arc4::emit(KeywordEvent {
            r#type: 7,
            amount: 42,
        });
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
