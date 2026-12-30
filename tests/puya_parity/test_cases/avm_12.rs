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
        itxn::field_application_args(Bytes::from_slice(selector!("update()void")));
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();

        assert(app.version() == 1);

        itxn::begin();
        itxn::field_reject_version(2);
        itxn::field_application_id(app);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_slice(selector!("delete()void")));
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
