#![no_std]

use puya_sdk::{
    Bytes, OnCompletion, TxnType, assert, base64, contract, crypto, itxn, method, selector,
};

#[contract(avm_version = 12)]
pub struct Contract;

#[contract]
impl Contract {
    #[method]
    pub fn test_falcon_verify(&self) {
        assert(!crypto::falcon_verify(
            Bytes::empty(),
            Bytes::empty(),
            Bytes::bzero(1793),
        ));
    }

    #[method]
    pub fn test_reject_version(&self) {
        let clear_prog = Bytes::from_slice(base64!("DIEBQw=="));
        let v0_approval = Bytes::from_slice(base64!(
            "DDEbQQAggASg6BhyNhoAjgEAAQAxGYEEEjEYEEQxRIEBEkSBAUMxGRQxGBQQQw=="
        ));
        let v1_approval = Bytes::from_slice(base64!(
            "DDEbQQAggAQkN408NhoAjgEAAQAxGYEFEjEYEEQxRIECEkSBAUMxGRQxGBQQQw=="
        ));

        itxn::begin();
        itxn::field_clear_state_program_pages(clear_prog);
        itxn::field_approval_program_pages(v0_approval);
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();

        let app = itxn::created_application_id();
        assert(app.version() == 0);

        itxn::begin();
        itxn::field_clear_state_program_pages(clear_prog);
        itxn::field_approval_program_pages(v1_approval);
        itxn::field_on_completion(OnCompletion::UpdateApplication);
        itxn::field_reject_version(1);
        itxn::field_application_id(app);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<TestCasesAvm12AbiMarker as TestCasesAvm12Abi>::update));
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();

        assert(app.version() == 1);

        itxn::begin();
        itxn::field_reject_version(2);
        itxn::field_application_id(app);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<TestCasesAvm12AbiMarker as TestCasesAvm12Abi>::delete));
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait TestCasesAvm12Abi {
    #[puya_sdk::method(name = "update")]
    fn update(&self);
    #[puya_sdk::method(name = "delete")]
    fn delete(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct TestCasesAvm12AbiMarker;
impl TestCasesAvm12Abi for TestCasesAvm12AbiMarker {}

