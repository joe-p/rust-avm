#![no_std]

use avm_sdk::{
    Address, AppId, Arc4Codec, AssetId, Bytes, DynamicBytes, String, TxnType, UInt512, arc4,
    global, itxn,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LogMessage {
    pub level: u64,
    pub message: String,
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LogStruct {
    pub level: arc4::UInt64,
    pub message: arc4::String,
}

#[inline(always)]
fn call_echo(app: AppId, s: &str) -> arc4::String {
    arc4::abi_call_1_ret(
        app,
        avm_macros::selector!("echo(string)string"),
        arc4::String::from_str(s),
    )
}

#[avm_macros::contract]
pub struct Greeter;

#[avm_macros::contract]
impl Greeter {
    #[avm_macros::method]
    pub fn test_is_a_b(&self, a: Bytes, b: Bytes, app: AppId) {
        arc4::abi_call_2(app, avm_macros::selector!("is_a_b(byte[],byte[])void"), a, b);
    }

    #[avm_macros::method]
    pub fn test_method_selector_kinds(&self, app: AppId) {
        avm_sdk::assert(call_echo(app, "test1").native() == String::from_str("echo: test1"));
        avm_sdk::assert(call_echo(app, "test2").native() == String::from_str("echo: test2"));
        avm_sdk::assert(call_echo(app, "test3").native() == String::from_str("echo: test3"));
        avm_sdk::assert(call_echo(app, "test4").native() == String::from_str("echo: test4"));
        avm_sdk::assert(call_echo(app, "test5").native() == String::from_str("echo: test5"));
    }

    #[avm_macros::method]
    pub fn test_method_overload(&self, app: AppId) {
        // Lazy `itxn.abi_call(...).submit()` does not decode LastLog unless `.result` is read.
        arc4::abi_call_1(
            app,
            avm_macros::selector!("echo(string)string"),
            arc4::String::from_str("typed + ignore"),
        );
        avm_sdk::assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: typed + ignore"),
        );

        let res = call_echo(app, "tuple");
        avm_sdk::assert(res.native() == String::from_str("echo: tuple"));
    }

    #[avm_macros::method]
    pub fn test_native_uint64(&self, app: AppId) {
        let sel = avm_macros::selector!("echo_native_uint64(uint64)uint64");
        let r1 = arc4::abi_call_1_ret::<u64, u64>(app, sel, 1);
        avm_sdk::assert(r1 == 2);
        let r2 = arc4::abi_call_1_ret::<arc4::UInt64, u64>(app, sel, arc4::UInt64::from_u64(1));
        avm_sdk::assert(r2 == r1);
    }

    #[avm_macros::method]
    pub fn test_native_biguint(&self, app: AppId) {
        let sel = avm_macros::selector!("echo_native_biguint(uint512)uint512");
        let r1 = arc4::abi_call_1_ret::<UInt512, UInt512>(app, sel, UInt512::from_u64(2));
        avm_sdk::assert(r1 == UInt512::from_u64(3));
        // Max-width uint512: (2^512 - 2) + 1 == 2^512 - 1
        let max_minus_1 = UInt512::from_bytes_unchecked(Bytes::from_slice(avm_macros::hex!(
            "fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffe"
        )));
        let max_u512 = UInt512::from_bytes_unchecked(Bytes::from_slice(avm_macros::hex!(
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
        )));
        let r_max = arc4::abi_call_1_ret::<UInt512, UInt512>(app, sel, max_minus_1);
        avm_sdk::assert(r_max == max_u512);
    }

    #[avm_macros::method]
    pub fn test_resource_encoding(&self, app_to_call: AppId, asset: AssetId) {
        let app = global::current_application_id();
        let acc = global::current_application_address();
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app_to_call);
        itxn::field_assets(asset);
        itxn::field_applications(app);
        itxn::field_accounts(acc);
        itxn::field_application_args(Bytes::from_slice(avm_macros::selector!(
            "echo_resource_by_index(asset,application,account)(uint64,uint64,address)"
        )));
        itxn::field_application_args(0u8.arc4_encode());
        itxn::field_application_args(1u8.arc4_encode());
        itxn::field_application_args(1u8.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        avm_sdk::assert(arc4::abi_return::<(AssetId, AppId, Address)>() == (asset, app, acc));
    }

    #[avm_macros::method]
    pub fn test_arc4_struct(&self, app: AppId) {
        let log_s = LogStruct {
            level: arc4::UInt64::from_u64(1),
            message: arc4::String::from_str("log 1"),
        };
        let res = arc4::abi_call_1_ret::<LogStruct, LogStruct>(
            app,
            avm_macros::selector!("echo_log_struct((uint64,string))(uint64,string)"),
            log_s,
        );
        avm_sdk::assert(res == log_s);
        let _ = DynamicBytes::empty();
        let _ = LogMessage {
            level: 1,
            message: String::empty(),
        };
    }
}
