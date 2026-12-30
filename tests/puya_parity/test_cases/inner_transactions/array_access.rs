#![no_std]

use puya_sdk::{Bytes, TxnType, arc4, assert, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const ALWAYS_APPROVE: &[u8] = &[0x09, 0x81, 0x01];

#[puya_macros::contract]
pub struct ArrayAccessContract;

#[puya_macros::contract]
impl ArrayAccessContract {
    #[puya_macros::method]
    pub fn test_branching_array_call(&self, maybe: arc4::Bool) {
        let prog = Bytes::from_slice(ALWAYS_APPROVE);
        if maybe.native() {
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_approval_program_pages(prog);
            itxn::field_clear_state_program_pages(prog);
            itxn::field_application_args(Bytes::from_str("1"));
            itxn::field_application_args(Bytes::from_str("2"));
            itxn::field_fee(0);
            itxn::submit();
        } else {
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_approval_program_pages(prog);
            itxn::field_clear_state_program_pages(prog);
            itxn::field_application_args(Bytes::from_str("3"));
            itxn::field_application_args(Bytes::from_str("4"));
            itxn::field_application_args(Bytes::from_str("5"));
            itxn::field_note(Bytes::from_str("different param set"));
            itxn::field_fee(0);
            itxn::submit();
        }
        if maybe.native() {
            assert(itxn::app_arg(0) == Bytes::from_str("1"));
            assert(itxn::app_arg(1) == Bytes::from_str("2"));
        } else {
            assert(itxn::app_arg(0) == Bytes::from_str("3"));
            assert(itxn::app_arg(1) == Bytes::from_str("4"));
            assert(itxn::app_arg(2) == Bytes::from_str("5"));
        }
    }
}
