#![no_std]

use avm_sdk::{Bytes, OnCompletion, String, TxnType, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const ALWAYS_APPROVE: &[u8] = &[0x09, 0x81, 0x01];

#[avm_macros::contract]
pub struct FieldTupleContract;

#[avm_macros::contract]
impl FieldTupleContract {
    #[avm_macros::method]
    pub fn test_assign_tuple(&self) {
        let prog = Bytes::from_slice(ALWAYS_APPROVE);

        // First 2-txn inner group
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_str("1a"));
        itxn::field_application_args(Bytes::from_str("2a"));
        itxn::field_application_args(Bytes::from_str("hello"));
        itxn::field_application_args(Bytes::from_str("world"));
        itxn::field_application_args(String::from_str("!").as_bytes());
        itxn::field_application_args(Bytes::from_u64(42));
        itxn::field_application_args(Bytes::from_u64(1));
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_str("3a"));
        itxn::field_application_args(Bytes::from_str("4a"));
        itxn::field_application_args(Bytes::from_str("5a"));
        itxn::field_note(Bytes::from_str("different param set"));
        itxn::field_fee(0);
        itxn::submit();

        avm_sdk::assert(itxn::group_app_arg(0, 0) == Bytes::from_str("1a"));
        avm_sdk::assert(itxn::group_app_arg(0, 1) == Bytes::from_str("2a"));
        avm_sdk::assert(itxn::group_app_arg(0, 2) == Bytes::from_str("hello"));
        avm_sdk::assert(itxn::group_app_arg(0, 3) == Bytes::from_str("world"));
        avm_sdk::assert(itxn::group_app_arg(0, 4) == Bytes::from_str("!"));
        avm_sdk::assert(itxn::group_app_arg(0, 5) == Bytes::from_u64(42));
        avm_sdk::assert(itxn::group_app_arg(0, 6) == Bytes::from_u64(1));
        avm_sdk::assert(itxn::app_arg(0) == Bytes::from_str("3a"));
        avm_sdk::assert(itxn::app_arg(1) == Bytes::from_str("4a"));
        avm_sdk::assert(itxn::app_arg(2) == Bytes::from_str("5a"));

        // Second 2-txn inner group (swapped order)
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_str("3b"));
        itxn::field_application_args(Bytes::from_str("4b"));
        itxn::field_application_args(Bytes::from_str("5b"));
        itxn::field_note(Bytes::from_str("different param set"));
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_str("1b"));
        itxn::field_application_args(Bytes::from_str("2b"));
        itxn::field_fee(0);
        itxn::submit();

        avm_sdk::assert(itxn::app_arg(0) == Bytes::from_str("1b"));
        avm_sdk::assert(itxn::app_arg(1) == Bytes::from_str("2b"));
        avm_sdk::assert(itxn::group_app_arg(0, 0) == Bytes::from_str("3b"));
        avm_sdk::assert(itxn::group_app_arg(0, 1) == Bytes::from_str("4b"));
        avm_sdk::assert(itxn::group_app_arg(0, 2) == Bytes::from_str("5b"));

        // Third 2-txn inner group
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_str("1c"));
        itxn::field_application_args(Bytes::from_str("2c"));
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_str("3c"));
        itxn::field_application_args(Bytes::from_str("4c"));
        itxn::field_application_args(Bytes::from_str("5c"));
        itxn::field_note(Bytes::from_str("different param set"));
        itxn::field_fee(0);
        itxn::submit();

        avm_sdk::assert(itxn::group_app_arg(0, 0) == Bytes::from_str("1c"));
        avm_sdk::assert(itxn::group_app_arg(0, 1) == Bytes::from_str("2c"));
        avm_sdk::assert(itxn::app_arg(0) == Bytes::from_str("3c"));
        avm_sdk::assert(itxn::app_arg(1) == Bytes::from_str("4c"));
        avm_sdk::assert(itxn::app_arg(2) == Bytes::from_str("5c"));
    }

    #[avm_macros::method]
    pub fn test_assign_tuple_mixed(&self) {
        let prog = Bytes::from_slice(ALWAYS_APPROVE);
        let extra = Bytes::from_str("some other value");
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_str("1a"));
        itxn::field_application_args(Bytes::from_str("2a"));
        itxn::field_fee(0);
        itxn::submit();

        avm_sdk::assert(itxn::app_arg(0) == Bytes::from_str("1a"));
        avm_sdk::assert(itxn::app_arg(1) == Bytes::from_str("2a"));
        avm_sdk::assert(extra == Bytes::from_str("some other value"));
    }
}
