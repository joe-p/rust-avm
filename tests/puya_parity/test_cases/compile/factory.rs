#![no_std]

use puya_sdk::arc4::AbiCall;
use puya_sdk::{
    Address, AppId, Arc4Codec, Bytes, OnCompletion, String, TxnType, arc4, assert, global, itxn,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const CHILD_APPROVAL: &[u8] = puya_macros::base64!("C4EBQw==");
const CHILD_CLEAR: &[u8] = puya_macros::base64!("C4EBQw==");

#[inline(always)]
fn deploy_child(
    sel: Option<Bytes>,
    arg1: Option<Bytes>,
    gu: u64,
    gb: u64,
    lu: u64,
    lb: u64,
    extra_pages: u64,
) -> AppId {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    if let Some(s) = sel {
        itxn::field_application_args(s);
    }
    if let Some(a) = arg1 {
        itxn::field_application_args(a);
    }
    itxn::field_approval_program_pages(Bytes::from_slice(CHILD_APPROVAL));
    itxn::field_clear_state_program_pages(Bytes::from_slice(CHILD_CLEAR));
    if gu != 0 {
        itxn::field_global_num_uint(gu);
    }
    if gb != 0 {
        itxn::field_global_num_byte_slice(gb);
    }
    if lu != 0 {
        itxn::field_local_num_uint(lu);
    }
    if lb != 0 {
        itxn::field_local_num_byte_slice(lb);
    }
    if extra_pages != 0 {
        itxn::field_extra_program_pages(extra_pages);
    }
    itxn::field_fee(0);
    itxn::submit();
    itxn::created_application_id()
}

#[inline(always)]
fn delete_child(app: AppId) {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app);
    itxn::field_application_args(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::delete));
    itxn::field_on_completion(OnCompletion::DeleteApplication);
    itxn::field_fee(0);
    itxn::submit();
}

#[puya_macros::contract]
pub struct HelloFactory;

#[puya_macros::contract]
impl HelloFactory {
    #[puya_macros::method]
    pub fn test_logicsig(&self) -> Address {
        puya_macros::logicsig_address!("0b810143")
    }

    #[puya_macros::method]
    pub fn test_compile_contract(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create)),
            Some(String::from_str("hello").arc4_encode()),
            0,
            1,
            0,
            0,
            0,
        );
        let res = __puya_client_CompileFactoryAbi::greet(app, String::from_str("world"))
            .submit_ret();
        delete_child(app);
        assert(res == String::from_str("hello world"));
    }

    #[puya_macros::method]
    pub fn test_compile_contract_tmpl(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create_2)),
            None,
            0,
            1,
            0,
            0,
            0,
        );
        let res = __puya_client_CompileFactoryAbi::greet(app, String::from_str("world"))
            .submit_ret();
        delete_child(app);
        assert(res == String::from_str("hey world"));
    }

    #[puya_macros::method]
    pub fn test_compile_contract_prfx(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create_2)),
            None,
            0,
            1,
            0,
            0,
            0,
        );
        let res = __puya_client_CompileFactoryAbi::greet(app, String::from_str("world"))
            .submit_ret();
        delete_child(app);
        assert(res == String::from_str("hi world"));
    }

    #[puya_macros::method]
    pub fn test_compile_contract_large(&self) {
        let app = deploy_child(None, None, 0, 0, 0, 0, 0);
        let res = AbiCall::new(app, puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::get_big_bytes_length))
            .submit_ret::<u64>();
        delete_child(app);
        assert(res == 4096);
    }

    #[puya_macros::method]
    pub fn test_arc4_create(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create)),
            Some(String::from_str("hello").arc4_encode()),
            0,
            1,
            0,
            0,
            0,
        );
        let res = __puya_client_CompileFactoryAbi::greet(app, String::from_str("world"))
            .submit_ret();
        delete_child(app);
        assert(res == String::from_str("hello world"));
    }

    #[puya_macros::method]
    pub fn test_arc4_create_tmpl(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create_2)),
            None,
            0,
            1,
            0,
            0,
            0,
        );
        let res = __puya_client_CompileFactoryAbi::greet(app, String::from_str("world"))
            .submit_ret();
        delete_child(app);
        assert(res == String::from_str("tmpl2 world"));
    }

    #[puya_macros::method]
    pub fn test_arc4_create_prfx(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create_2)),
            None,
            0,
            1,
            0,
            0,
            0,
        );
        let res = __puya_client_CompileFactoryAbi::greet(app, String::from_str("world"))
            .submit_ret();
        delete_child(app);
        assert(res == String::from_str("prfx2 world"));
    }

    #[puya_macros::method]
    pub fn test_arc4_create_large(&self) {
        let app = deploy_child(None, None, 0, 0, 0, 0, 0);
        let res = AbiCall::new(app, puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::get_big_bytes_length))
            .submit_ret::<u64>();
        assert(res == 4096);
        delete_child(app);
    }

    #[puya_macros::method]
    pub fn test_arc4_create_modified_compiled(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create)),
            Some(String::from_str("hey").arc4_encode()),
            4,
            6,
            3,
            5,
            0,
        );
        assert(app.local_num_uint() == 3);
        assert(app.global_num_uint() == 4);
        assert(app.local_num_byte_slice() == 5);
        assert(app.global_num_byte_slice() == 6);
        let res = __puya_client_CompileFactoryAbi::greet(app, String::from_str("there"))
            .submit_ret();
        assert(res == String::from_str("hey there"));
        delete_child(app);
    }

    #[puya_macros::method]
    pub fn test_arc4_update(&self) {
        let app = deploy_child(None, None, 2, 2, 2, 2, 1);
        let r1 = __puya_client_CompileFactoryAbi::greet(app, String::from_str("there"))
            .submit_ret();
        assert(r1 == String::from_str("hi there"));

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app);
        itxn::field_on_completion(OnCompletion::UpdateApplication);
        itxn::field_approval_program_pages(Bytes::from_slice(CHILD_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(CHILD_CLEAR));
        itxn::field_fee(0);
        itxn::submit();

        let r2 = __puya_client_CompileFactoryAbi::greet(app, String::from_str("there"))
            .submit_ret();
        assert(r2 == String::from_str("hi there"));
        delete_child(app);
    }

    #[puya_macros::method]
    pub fn test_other_constants(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create_3)),
            None,
            0,
            4,
            0,
            0,
            0,
        );
        let _ = arc4::abi_return::<u64>();
        let res = __puya_client_CompileFactoryAbi::greet_2(app, String::from_str("Johnny"))
            .submit_ret();
        assert(
            res == Bytes::from_str("hello Johnny5")
                .concat(global::zero_address().as_bytes())
                .concat(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::something)),
        );
        delete_child(app);
    }

    #[puya_macros::method]
    pub fn test_abi_call_create_params(&self) {
        let app = deploy_child(
            Some(puya_sdk::arc4::method_selector(<CompileFactoryAbiMarker as CompileFactoryAbi>::create)),
            Some(String::from_str("hey").arc4_encode()),
            0,
            1,
            0,
            0,
            0,
        );
        let res = __puya_client_CompileFactoryAbi::greet(app, String::from_str("there"))
            .submit_ret();
        assert(res == String::from_str("hey there"));
        delete_child(app);
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait CompileFactoryAbi {
    #[puya_sdk::method(name = "delete")]
    fn delete(&self);
    #[puya_sdk::method(name = "create")]
    fn create(&self, arg0: puya_sdk::String);
    #[puya_sdk::method(name = "greet")]
    fn greet(&self, arg0: puya_sdk::String) -> puya_sdk::String;
    #[puya_sdk::method(name = "create")]
    fn create_2(&self);
    #[puya_sdk::method(name = "get_big_bytes_length")]
    fn get_big_bytes_length(&self) -> u64;
    #[puya_sdk::method(name = "create")]
    fn create_3(&self) -> u64;
    #[puya_sdk::method(name = "greet")]
    fn greet_2(&self, arg0: puya_sdk::String) -> puya_sdk::Bytes;
    #[puya_sdk::method(name = "something")]
    fn something(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct CompileFactoryAbiMarker;
impl CompileFactoryAbi for CompileFactoryAbiMarker {}

