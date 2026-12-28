#![no_std]

use avm_sdk::{Bytes, GlobalState, OnCompletion, TxnType, global, itxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const LOG_1ST_ARG_AND_APPROVE: &[u8] = &[0x09, 0x36, 0x1a, 0x00, 0xb0, 0x81, 0x01];
const ALWAYS_APPROVE: &[u8] = &[0x09, 0x81, 0x01];

fn name_state() -> GlobalState<Bytes> {
    GlobalState::new(b"name")
}

fn test1() {
    let app_addr = global::current_application_address();
    let name = name_state();
    name.set(Bytes::from_str("AST1"));
    let saved_name = name.value();
    name.set(Bytes::from_str("AST2"));

    itxn::begin();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_total(1000);
    itxn::field_config_asset_name(saved_name);
    itxn::field_config_asset_unit_name(Bytes::from_str("unit"));
    itxn::field_config_asset_decimals(3);
    itxn::field_config_asset_manager(app_addr);
    itxn::field_config_asset_reserve(app_addr);
    itxn::field_fee(0);
    itxn::submit();
    let asset1_name = itxn::config_asset_name();
    let asset1_id = itxn::created_asset_id();

    itxn::begin();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_total(1000);
    itxn::field_config_asset_name(name.value());
    itxn::field_config_asset_unit_name(Bytes::from_str("unit"));
    itxn::field_config_asset_decimals(3);
    itxn::field_config_asset_manager(app_addr);
    itxn::field_config_asset_reserve(app_addr);
    itxn::field_fee(0);
    itxn::submit();
    let asset2_name = itxn::config_asset_name();
    let asset2_id = itxn::created_asset_id();

    avm_sdk::assert(asset1_name == Bytes::from_str("AST1"));
    avm_sdk::assert(asset2_name == Bytes::from_str("AST2"));
    avm_sdk::assert(asset1_id.name() == Bytes::from_str("AST1"));
    avm_sdk::assert(asset2_id.name() == Bytes::from_str("AST2"));

    let prog = Bytes::from_slice(ALWAYS_APPROVE);
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_approval_program_pages(prog);
    itxn::field_clear_state_program_pages(prog);
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_total(1000);
    itxn::field_config_asset_name(Bytes::from_str("AST3"));
    itxn::field_config_asset_unit_name(Bytes::from_str("unit"));
    itxn::field_config_asset_decimals(3);
    itxn::field_config_asset_manager(app_addr);
    itxn::field_config_asset_reserve(app_addr);
    itxn::field_fee(0);
    itxn::submit();

    avm_sdk::assert(itxn::group_created_application_id(0).0 != 0);
    avm_sdk::assert(itxn::config_asset_name() == Bytes::from_str("AST3"));

    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_approval_program_pages(prog);
    itxn::field_clear_state_program_pages(prog);
    itxn::field_note(Bytes::from_str("3rd"));
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_total(1000);
    itxn::field_config_asset_name(Bytes::from_str("AST3"));
    itxn::field_config_asset_unit_name(Bytes::from_str("unit"));
    itxn::field_config_asset_decimals(3);
    itxn::field_config_asset_manager(app_addr);
    itxn::field_config_asset_reserve(app_addr);
    itxn::field_note(Bytes::from_str("3rd"));
    itxn::field_fee(0);
    itxn::submit();
}

fn test2() {
    let prog = Bytes::from_slice(ALWAYS_APPROVE);
    if tx::num_app_args() != 0 {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_application_args(Bytes::from_str("1"));
        itxn::field_application_args(Bytes::from_str("2"));
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_note(Bytes::from_str("with args param set"));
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
        itxn::field_note(Bytes::from_str("no args param set"));
        itxn::field_fee(0);
        itxn::submit();
    }
    avm_sdk::assert(itxn::app_arg(0) == Bytes::from_str("1"));
    avm_sdk::assert(itxn::app_arg(1) == Bytes::from_str("2"));
    let first_note = itxn::note();

    if tx::num_app_args() > 1 {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(prog);
        itxn::field_clear_state_program_pages(prog);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_str("42"));
        itxn::field_fee(0);
        itxn::submit();
        avm_sdk::assert(itxn::app_arg(0) == Bytes::from_str("42"));
        avm_sdk::assert(first_note == Bytes::from_str("with args param set"));
    }
}

#[inline(always)]
fn stage_log_app(is_first: bool, arg: &'static str) {
    itxn::begin_or_next(is_first);
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_approval_program_pages(Bytes::from_slice(LOG_1ST_ARG_AND_APPROVE));
    itxn::field_clear_state_program_pages(Bytes::from_slice(ALWAYS_APPROVE));
    itxn::field_on_completion(OnCompletion::DeleteApplication);
    itxn::field_application_args(Bytes::from_str(arg));
    itxn::field_fee(0);
}

fn test3() {
    stage_log_app(true, "1");
    stage_log_app(false, "2");
    stage_log_app(false, "3");
    stage_log_app(false, "4");
    stage_log_app(false, "5");
    stage_log_app(false, "6");
    stage_log_app(false, "7");
    stage_log_app(false, "8");
    stage_log_app(false, "9");
    stage_log_app(false, "10");
    stage_log_app(false, "11");
    stage_log_app(false, "12");
    stage_log_app(false, "13");
    stage_log_app(false, "14");
    stage_log_app(false, "15");
    stage_log_app(false, "16");
    itxn::submit();

    avm_sdk::assert(itxn::group_log(0, 0) == Bytes::from_str("1"));
    avm_sdk::assert(itxn::group_log(1, 0) == Bytes::from_str("2"));
    avm_sdk::assert(itxn::group_log(2, 0) == Bytes::from_str("3"));
    avm_sdk::assert(itxn::group_log(3, 0) == Bytes::from_str("4"));
    avm_sdk::assert(itxn::group_log(4, 0) == Bytes::from_str("5"));
    avm_sdk::assert(itxn::group_log(5, 0) == Bytes::from_str("6"));
    avm_sdk::assert(itxn::group_log(6, 0) == Bytes::from_str("7"));
    avm_sdk::assert(itxn::group_log(7, 0) == Bytes::from_str("8"));
    avm_sdk::assert(itxn::group_log(8, 0) == Bytes::from_str("9"));
    avm_sdk::assert(itxn::group_log(9, 0) == Bytes::from_str("10"));
    avm_sdk::assert(itxn::group_log(10, 0) == Bytes::from_str("11"));
    avm_sdk::assert(itxn::group_log(11, 0) == Bytes::from_str("12"));
    avm_sdk::assert(itxn::group_log(12, 0) == Bytes::from_str("13"));
    avm_sdk::assert(itxn::group_log(13, 0) == Bytes::from_str("14"));
    avm_sdk::assert(itxn::group_log(14, 0) == Bytes::from_str("15"));
    avm_sdk::assert(itxn::log(0) == Bytes::from_str("16"));

    avm_sdk::assert(itxn::group_tx_id(0) != itxn::group_tx_id(1));
    avm_sdk::assert(itxn::group_tx_id(2).len() == 32);
    avm_sdk::assert(itxn::group_tx_id(3) != Bytes::empty());
}

fn test4() {
    let lots_of_bytes = Bytes::bzero(2044);
    let approval_1 = Bytes::from_slice(ALWAYS_APPROVE);
    let approval_2 = Bytes::from_slice(&[0x80, 0xfc, 0x0f])
        .concat(lots_of_bytes)
        .concat(Bytes::from_slice(&[0x48]));

    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_approval_program_pages(approval_1);
    itxn::field_approval_program_pages(approval_2);
    itxn::field_approval_program_pages(approval_2);
    itxn::field_approval_program_pages(approval_2);
    itxn::field_clear_state_program_pages(approval_1);
    itxn::field_on_completion(OnCompletion::DeleteApplication);
    itxn::field_application_args(Bytes::from_str("1"));
    itxn::field_extra_program_pages(3);
    itxn::field_fee(0);
    itxn::submit();

    avm_sdk::assert(itxn::extra_program_pages() == 3);
    avm_sdk::assert(itxn::num_approval_program_pages() == 2);
    let len2 = approval_2.len();
    avm_sdk::assert(
        itxn::approval_program_page(0)
            == approval_1.concat(approval_2).concat(approval_2.extract(0, len2 - 3)),
    );
    avm_sdk::assert(
        itxn::approval_program_page(1) == approval_2.extract_from(len2 - 3).concat(approval_2),
    );
    avm_sdk::assert(itxn::num_clear_state_program_pages() == 1);
    avm_sdk::assert(itxn::clear_state_program_page(0) == approval_1);
}

#[avm_macros::approval]
pub extern "C" fn approval() -> u64 {
    if tx::application_id() == 0 {
        name_state().set(Bytes::empty());
    }
    if tx::num_app_args() != 0 {
        let arg0 = tx::app_arg(0);
        if arg0 == Bytes::from_str("test1") {
            test1();
        } else if arg0 == Bytes::from_str("test2") {
            test2();
        } else if arg0 == Bytes::from_str("test3") {
            test3();
        } else if arg0 == Bytes::from_str("test4") {
            test4();
        }
    }
    1
}

#[avm_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
