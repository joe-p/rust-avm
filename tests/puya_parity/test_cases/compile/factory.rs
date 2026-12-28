#![no_std]

use avm_sdk::{
    Address, AppId, Arc4Codec, Bytes, OnCompletion, String, TxnType, arc4, global, itxn,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const CHILD_APPROVAL: &[u8] = avm_macros::base64!("C4EBQw==");
const CHILD_CLEAR: &[u8] = avm_macros::base64!("C4EBQw==");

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
    itxn::field_application_args(Bytes::from_slice(avm_macros::selector!("delete()void")));
    itxn::field_on_completion(OnCompletion::DeleteApplication);
    itxn::field_fee(0);
    itxn::submit();
}

#[avm_macros::contract]
pub struct HelloFactory;

#[avm_macros::contract]
impl HelloFactory {
    #[avm_macros::method]
    pub fn test_logicsig(&self) -> Address {
        avm_macros::logicsig_address!("0b810143")
    }

    #[avm_macros::method]
    pub fn test_compile_contract(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create(string)void"))),
            Some(String::from_str("hello").arc4_encode()),
            0,
            1,
            0,
            0,
            0,
        );
        let res = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("world"),
        );
        delete_child(app);
        avm_sdk::assert(res == String::from_str("hello world"));
    }

    #[avm_macros::method]
    pub fn test_compile_contract_tmpl(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create()void"))),
            None,
            0,
            1,
            0,
            0,
            0,
        );
        let res = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("world"),
        );
        delete_child(app);
        avm_sdk::assert(res == String::from_str("hey world"));
    }

    #[avm_macros::method]
    pub fn test_compile_contract_prfx(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create()void"))),
            None,
            0,
            1,
            0,
            0,
            0,
        );
        let res = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("world"),
        );
        delete_child(app);
        avm_sdk::assert(res == String::from_str("hi world"));
    }

    #[avm_macros::method]
    pub fn test_compile_contract_large(&self) {
        let app = deploy_child(None, None, 0, 0, 0, 0, 0);
        let res = arc4::abi_call_0_ret::<u64>(
            app,
            avm_macros::selector!("get_big_bytes_length()uint64"),
        );
        delete_child(app);
        avm_sdk::assert(res == 4096);
    }

    #[avm_macros::method]
    pub fn test_arc4_create(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create(string)void"))),
            Some(String::from_str("hello").arc4_encode()),
            0,
            1,
            0,
            0,
            0,
        );
        let res = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("world"),
        );
        delete_child(app);
        avm_sdk::assert(res == String::from_str("hello world"));
    }

    #[avm_macros::method]
    pub fn test_arc4_create_tmpl(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create()void"))),
            None,
            0,
            1,
            0,
            0,
            0,
        );
        let res = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("world"),
        );
        delete_child(app);
        avm_sdk::assert(res == String::from_str("tmpl2 world"));
    }

    #[avm_macros::method]
    pub fn test_arc4_create_prfx(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create()void"))),
            None,
            0,
            1,
            0,
            0,
            0,
        );
        let res = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("world"),
        );
        delete_child(app);
        avm_sdk::assert(res == String::from_str("prfx2 world"));
    }

    #[avm_macros::method]
    pub fn test_arc4_create_large(&self) {
        let app = deploy_child(None, None, 0, 0, 0, 0, 0);
        let res = arc4::abi_call_0_ret::<u64>(
            app,
            avm_macros::selector!("get_big_bytes_length()uint64"),
        );
        avm_sdk::assert(res == 4096);
        delete_child(app);
    }

    #[avm_macros::method]
    pub fn test_arc4_create_modified_compiled(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create(string)void"))),
            Some(String::from_str("hey").arc4_encode()),
            4,
            6,
            3,
            5,
            0,
        );
        avm_sdk::assert(app.local_num_uint() == 3);
        avm_sdk::assert(app.global_num_uint() == 4);
        avm_sdk::assert(app.local_num_byte_slice() == 5);
        avm_sdk::assert(app.global_num_byte_slice() == 6);
        let res = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("there"),
        );
        avm_sdk::assert(res == String::from_str("hey there"));
        delete_child(app);
    }

    #[avm_macros::method]
    pub fn test_arc4_update(&self) {
        let app = deploy_child(None, None, 2, 2, 2, 2, 1);
        let r1 = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("there"),
        );
        avm_sdk::assert(r1 == String::from_str("hi there"));

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app);
        itxn::field_on_completion(OnCompletion::UpdateApplication);
        itxn::field_approval_program_pages(Bytes::from_slice(CHILD_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(CHILD_CLEAR));
        itxn::field_fee(0);
        itxn::submit();

        let r2 = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("there"),
        );
        avm_sdk::assert(r2 == String::from_str("hi there"));
        delete_child(app);
    }

    #[avm_macros::method]
    pub fn test_other_constants(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create()uint64"))),
            None,
            0,
            4,
            0,
            0,
            0,
        );
        let _ = arc4::abi_return::<u64>();
        let res = arc4::abi_call_1_ret::<String, Bytes>(
            app,
            avm_macros::selector!("greet(string)byte[]"),
            String::from_str("Johnny"),
        );
        avm_sdk::assert(
            res == Bytes::from_str("hello Johnny5")
                .concat(global::zero_address().as_bytes())
                .concat(Bytes::from_slice(avm_macros::selector!("something()void"))),
        );
        delete_child(app);
    }

    #[avm_macros::method]
    pub fn test_abi_call_create_params(&self) {
        let app = deploy_child(
            Some(Bytes::from_slice(avm_macros::selector!("create(string)void"))),
            Some(String::from_str("hey").arc4_encode()),
            0,
            1,
            0,
            0,
            0,
        );
        let res = arc4::abi_call_1_ret::<String, String>(
            app,
            avm_macros::selector!("greet(string)string"),
            String::from_str("there"),
        );
        avm_sdk::assert(res == String::from_str("hey there"));
        delete_child(app);
    }
}
