#![no_std]

use puya_sdk::{AppId, Arc4Codec, Bytes, GlobalState, TxnType, arc4, assert, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const HELLO_WORLD_APPROVAL: &[u8] = puya_macros::hex!(
    "0a200101311b410026800402bece11361a008e0100010031191444311844361a018800158004151f7c754c50b02243311914443118144422438a01018bff570200800748656c6c6f2c204c504915165706004c5089"
);
const HELLO_WORLD_CLEAR: &[u8] = &[0x0a, 0x81, 0x01];

#[puya_macros::contract]
pub struct Greeter {
    pub hello_app: GlobalState<AppId>,
}

#[puya_macros::contract]
impl Greeter {
    #[puya_macros::init]
    pub fn init(&self) {
        self.hello_app.set(AppId(0));
    }

    #[puya_macros::method]
    pub fn bootstrap(&self) -> u64 {
        assert(self.hello_app.value().0 == 0);
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(Bytes::from_slice(HELLO_WORLD_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(HELLO_WORLD_CLEAR));
        itxn::field_fee(0);
        itxn::submit();
        let created = itxn::created_application_id();
        self.hello_app.set(created);
        created.0
    }

    #[puya_macros::method]
    pub fn log_greetings(&self, name: arc4::String) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(self.hello_app.value());
        itxn::field_application_args(puya_sdk::arc4::method_selector(<InnerTransactionsC2cAbiMarker as InnerTransactionsC2cAbi>::hello));
        itxn::field_application_args(name.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        let greeting = arc4::abi_return::<arc4::String>();
        puya_sdk::log_many!(Bytes::from_str("HelloWorld returned: "), greeting.native());
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait InnerTransactionsC2cAbi {
    #[puya_sdk::method(name = "hello")]
    fn hello(&self, arg0: puya_sdk::String) -> puya_sdk::String;
}

#[allow(dead_code, non_camel_case_types)]
struct InnerTransactionsC2cAbiMarker;
impl InnerTransactionsC2cAbi for InnerTransactionsC2cAbiMarker {}

