#![no_std]

use puya_sdk::{AppId, Arc4Codec, Bytes, TxnType, arc4, assert, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
fn submit_acfg_and_call(app: AppId, selector: puya_sdk::Bytes, a: Bytes, b: Bytes, note: Option<Bytes>) {
    itxn::begin();
    itxn::field_type_enum(TxnType::AssetConfig);
    itxn::field_config_asset_unit_name(Bytes::from_str("TST"));
    itxn::field_config_asset_name(Bytes::from_str("TEST"));
    itxn::field_config_asset_total(1);
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app);
    itxn::field_application_args(selector);
    itxn::field_application_args(a.arc4_encode());
    itxn::field_application_args(b.arc4_encode());
    if let Some(n) = note {
        itxn::field_note(n);
    }
    itxn::field_fee(0);
    itxn::submit();
}

/// Mirrors `test_cases/typed_itxn_abi_call_txn/caller.py`: `itxn.abi_call(...).submit()`
/// only decodes `itxn LastLog` when `.result` is actually accessed.
#[puya_macros::contract]
pub struct Caller;

#[puya_macros::contract]
impl Caller {
    #[puya_macros::method]
    pub fn test_call_with_txn(&self, a: Bytes, b: Bytes, app: AppId) {
        submit_acfg_and_call(
            app,
            puya_sdk::arc4::method_selector(<TypedItxnAbiCallTxnCallerAbiMarker as TypedItxnAbiCallTxnCallerAbi>::call_with_txn),
            a,
            b,
            None,
        );
        let asset_id = arc4::abi_return::<u64>();
        assert(asset_id != 0);
    }

    #[puya_macros::method]
    pub fn test_call_with_acfg(&self, a: Bytes, b: Bytes, app: AppId) {
        submit_acfg_and_call(
            app,
            puya_sdk::arc4::method_selector(<TypedItxnAbiCallTxnCallerAbiMarker as TypedItxnAbiCallTxnCallerAbi>::call_with_acfg),
            a,
            b,
            None,
        );
    }

    #[puya_macros::method]
    pub fn test_call_with_infer(&self, a: Bytes, b: Bytes, app: AppId) {
        submit_acfg_and_call(
            app,
            puya_sdk::arc4::method_selector(<TypedItxnAbiCallTxnCallerAbiMarker as TypedItxnAbiCallTxnCallerAbi>::call_with_acfg),
            a,
            b,
            None,
        );
    }

    #[puya_macros::method]
    pub fn test_call_with_acfg_no_return(&self, a: Bytes, b: Bytes, app: AppId) {
        submit_acfg_and_call(
            app,
            puya_sdk::arc4::method_selector(<TypedItxnAbiCallTxnCallerAbiMarker as TypedItxnAbiCallTxnCallerAbi>::call_with_acfg_no_return),
            a,
            b,
            Some(Bytes::from_str("1")),
        );
        let note = itxn::note();
        assert(note == Bytes::from_str("1"));
        let note_copy = note;
        assert(note_copy == note);
        let asset_id = itxn::group_created_asset_id(0).0;
        assert(asset_id != 0);
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait TypedItxnAbiCallTxnCallerAbi {
    #[puya_sdk::method(name = "call_with_txn")]
    fn call_with_txn(&self, arg0: puya_sdk::Bytes, arg1: puya_sdk::gtxn::Transaction, arg2: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "call_with_acfg")]
    fn call_with_acfg(&self, arg0: puya_sdk::Bytes, arg1: puya_sdk::gtxn::AssetConfigTxn, arg2: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "call_with_acfg_no_return")]
    fn call_with_acfg_no_return(&self, arg0: puya_sdk::Bytes, arg1: puya_sdk::gtxn::AssetConfigTxn, arg2: puya_sdk::Bytes);
}

#[allow(dead_code, non_camel_case_types)]
struct TypedItxnAbiCallTxnCallerAbiMarker;
impl TypedItxnAbiCallTxnCallerAbi for TypedItxnAbiCallTxnCallerAbiMarker {}

