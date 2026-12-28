#![no_std]

use avm_sdk::{AppId, Bytes, TxnType, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const CHILD_APPROVAL: &[u8] = avm_macros::base64!("C4EBQw==");
const CHILD_CLEAR: &[u8] = avm_macros::base64!("C4EBQw==");

#[avm_macros::contract]
pub struct Factory;

#[avm_macros::contract]
impl Factory {
    #[avm_macros::method]
    pub fn deploy_a(&self) -> AppId {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(Bytes::from_slice(CHILD_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(CHILD_CLEAR));
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_application_id()
    }

    #[avm_macros::method]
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
