#![no_std]

use puya_sdk::{Bytes, OnCompletion, TxnType, assert, itxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::approval]
pub extern "C" fn approval() -> u64 {
    let n = tx::application_id();
    itxn::begin();
    let txn_type = Bytes::bzero(n).concat(Bytes::from_str("pay"));
    let type_enum = n + 6;
    itxn::field_type(txn_type);
    puya_sdk::intrinsics::itxn_field_type_enum(type_enum);

    let approval_p = Bytes::bzero(n).concat(Bytes::from_slice(puya_macros::hex!("0a")));
    let approval_page = Bytes::bzero(n).concat(Bytes::from_slice(puya_macros::hex!("810143")));
    itxn::field_approval_program(approval_p);
    itxn::field_approval_program_pages(approval_page);

    let clear_p = Bytes::bzero(n);
    let clear_page = Bytes::bzero(n).concat(Bytes::from_slice(puya_macros::hex!("0a8101")));
    itxn::field_clear_state_program(clear_p);
    itxn::field_clear_state_program_pages(clear_page);

    itxn::field_on_completion(OnCompletion::DeleteApplication);
    itxn::field_fee(0);
    itxn::submit();

    assert(itxn::type_enum() == TxnType::ApplicationCall as u64);
    assert(itxn::approval_program() == Bytes::from_slice(puya_macros::hex!("0a810143")));
    assert(itxn::clear_state_program() == Bytes::from_slice(puya_macros::hex!("0a8101")));
    1
}

#[puya_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
