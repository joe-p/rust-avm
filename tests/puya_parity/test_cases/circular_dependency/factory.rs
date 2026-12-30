#![no_std]

use puya_sdk::{AppId, Bytes, TxnType, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const CHILD_APPROVAL: &[u8] = puya_macros::base64!("C4EBQw==");
const CHILD_CLEAR: &[u8] = puya_macros::base64!("C4EBQw==");

#[puya_macros::contract]
pub struct Factory;

#[puya_macros::contract]
impl Factory {
    #[puya_macros::method]
    pub fn deploy_a(&self) -> AppId {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(Bytes::from_slice(CHILD_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(CHILD_CLEAR));
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_application_id()
    }

    #[puya_macros::method]
    pub fn deploy_b(&self) -> AppId {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(Bytes::from_slice(CHILD_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(CHILD_CLEAR));
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_application_id()
    }
}
