#![no_std]

use puya_sdk::arc4::AbiCall;
use puya_sdk::{
    Address, AppId, Arc4Codec, AssetId, Bytes, DynamicBytes, String, TxnType, BigUInt, arc4, assert,
    global, itxn,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LogMessage {
    pub level: u64,
    pub message: String,
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LogStruct {
    pub level: arc4::UInt64,
    pub message: arc4::String,
}

#[inline(always)]
fn call_echo(app: AppId, s: &str) -> arc4::String {
    AbiCall::new(app, puya_macros::selector!("echo(string)string"))
        .args((arc4::String::from_str(s),))
        .submit_ret::<arc4::String>()
}

#[puya_macros::contract]
pub struct Greeter;

#[puya_macros::contract]
impl Greeter {
    #[puya_macros::method]
    pub fn test_is_a_b(&self, a: Bytes, b: Bytes, app: AppId) {
        AbiCall::new(app, puya_macros::selector!("is_a_b(byte[],byte[])void"))
            .args((a, b))
            .submit();
    }

    #[puya_macros::method]
    pub fn test_method_selector_kinds(&self, app: AppId) {
        assert(call_echo(app, "test1").native() == String::from_str("echo: test1"));
        assert(call_echo(app, "test2").native() == String::from_str("echo: test2"));
        assert(call_echo(app, "test3").native() == String::from_str("echo: test3"));
        assert(call_echo(app, "test4").native() == String::from_str("echo: test4"));
        assert(call_echo(app, "test5").native() == String::from_str("echo: test5"));
    }

    #[puya_macros::method]
    pub fn test_method_overload(&self, app: AppId) {
        // Lazy `itxn.abi_call(...).submit()` does not decode LastLog unless `.result` is read.
        AbiCall::new(app, puya_macros::selector!("echo(string)string"))
            .args((arc4::String::from_str("typed + ignore"),))
            .submit();
        assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: typed + ignore"),
        );

        let res = call_echo(app, "tuple");
        assert(res.native() == String::from_str("echo: tuple"));
    }

    #[puya_macros::method]
    pub fn test_native_uint64(&self, app: AppId) {
        let sel = puya_macros::selector!("echo_native_uint64(uint64)uint64");
        let r1 = AbiCall::new(app, sel).args((1u64,)).submit_ret::<u64>();
        assert(r1 == 2);
        let r2 = AbiCall::new(app, sel)
            .args((arc4::UInt64::from_u64(1),))
            .submit_ret::<u64>();
        assert(r2 == r1);
    }

    #[puya_macros::method]
    pub fn test_native_biguint(&self, app: AppId) {
        let sel = puya_macros::selector!("echo_native_biguint(uint512)uint512");
        let r1 = AbiCall::new(app, sel)
            .args((BigUInt::from_u64(2),))
            .submit_ret::<BigUInt>();
        assert(r1 == BigUInt::from_u64(3));
        // Max-width uint512: (2^512 - 2) + 1 == 2^512 - 1
        let max_minus_1 = BigUInt::from_bytes_unchecked(Bytes::from_slice(puya_macros::hex!(
            "fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffe"
        )));
        let max_u512 = BigUInt::from_bytes_unchecked(Bytes::from_slice(puya_macros::hex!(
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
        )));
        let r_max = AbiCall::new(app, sel)
            .args((max_minus_1,))
            .submit_ret::<BigUInt>();
        assert(r_max == max_u512);
    }

    #[puya_macros::method]
    pub fn test_resource_encoding(&self, app_to_call: AppId, asset: AssetId) {
        let app = global::current_application_id();
        let acc = global::current_application_address();
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app_to_call);
        itxn::field_assets(asset);
        itxn::field_applications(app);
        itxn::field_accounts(acc);
        itxn::field_application_args(Bytes::from_slice(puya_macros::selector!(
            "echo_resource_by_index(asset,application,account)(uint64,uint64,address)"
        )));
        itxn::field_application_args(0u8.arc4_encode());
        itxn::field_application_args(1u8.arc4_encode());
        itxn::field_application_args(1u8.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        assert(arc4::abi_return::<(AssetId, AppId, Address)>() == (asset, app, acc));
    }

    #[puya_macros::method]
    pub fn test_arc4_struct(&self, app: AppId) {
        let log_s = LogStruct {
            level: arc4::UInt64::from_u64(1),
            message: arc4::String::from_str("log 1"),
        };
        let res = AbiCall::new(
            app,
            puya_macros::selector!("echo_log_struct((uint64,string))(uint64,string)"),
        )
        .args((log_s,))
        .submit_ret::<LogStruct>();
        assert(res == log_s);
        let _ = DynamicBytes::empty();
        let _ = LogMessage {
            level: 1,
            message: String::empty(),
        };
    }
}
