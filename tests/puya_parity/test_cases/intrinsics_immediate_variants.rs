#![no_std]

use puya_sdk::{Bytes, OnCompletion, TxnType, approval, assert, clear, hex, itxn, tx};

#[approval]
pub fn approval() -> u64 {
    let num_app_args = tx::num_app_args();
    assert(tx::group_num_app_args(0) == num_app_args);
    let zero = 0u64;
    assert(tx::group_num_app_args(zero) == num_app_args);

    let first_arg = tx::app_arg(0);
    assert(tx::app_arg(zero) == first_arg);
    assert(tx::group_app_arg(0, 0) == first_arg);
    assert(tx::group_app_arg(0, zero) == first_arg);
    assert(tx::group_app_arg(zero, 0) == first_arg);
    assert(tx::group_app_arg(zero, zero) == first_arg);

    let noop = Bytes::from_slice(hex!("068101"));
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_on_completion(OnCompletion::DeleteApplication);
    itxn::field_approval_program(noop);
    itxn::field_clear_state_program(noop);
    itxn::field_fee(0);
    itxn::field_application_args(first_arg);
    let second_arg = first_arg.concat(Bytes::from_str("2"));
    itxn::field_application_args(second_arg);
    itxn::submit();

    assert(itxn::num_app_args() == 2);
    assert(itxn::app_arg(0) == first_arg);
    assert(itxn::app_arg(1) == second_arg);

    assert(itxn::group_num_app_args(0) == 2);
    assert(itxn::group_app_arg(0, zero) == first_arg);
    let one = 1u64;
    assert(itxn::group_app_arg(0, one) == second_arg);
    assert(itxn::group_app_arg(0, 0) == first_arg);
    assert(itxn::group_app_arg(0, 1) == second_arg);

    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
