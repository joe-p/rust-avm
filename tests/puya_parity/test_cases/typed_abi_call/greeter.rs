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
    AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo))
        .args((arc4::String::from_str(s),))
        .submit_ret::<arc4::String>()
}

#[inline(always)]
fn call_resource_by_index(
    app_to_call: AppId,
    asset: AssetId,
    app: AppId,
    acc: Address,
) -> (AssetId, AppId, Address) {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app_to_call);
    itxn::field_assets(asset);
    itxn::field_applications(app);
    itxn::field_accounts(acc);
    itxn::field_application_args(puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_resource_by_index));
    itxn::field_application_args(0u8.arc4_encode());
    itxn::field_application_args(1u8.arc4_encode());
    itxn::field_application_args(1u8.arc4_encode());
    itxn::field_fee(0);
    itxn::submit();
    arc4::abi_return::<(AssetId, AppId, Address)>()
}

#[inline(always)]
fn call_resource_by_value(
    app_to_call: AppId,
    asset: AssetId,
    app: AppId,
    acc: Address,
) -> (AssetId, AppId, Address) {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app_to_call);
    itxn::field_application_args(puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_resource_by_value));
    itxn::field_application_args(asset.arc4_encode());
    itxn::field_application_args(app.arc4_encode());
    itxn::field_application_args(acc.arc4_encode());
    itxn::field_fee(0);
    itxn::submit();
    arc4::abi_return::<(AssetId, AppId, Address)>()
}

#[inline(always)]
fn call_native_tuple(
    app: AppId,
    s: String,
    b: Bytes,
    u: u64,
    bu: BigUInt,
) -> (String, Bytes, u64, BigUInt) {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app);
    itxn::field_application_args(puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_native_tuple));
    itxn::field_application_args(s.arc4_encode());
    itxn::field_application_args(b.arc4_encode());
    itxn::field_application_args(u.arc4_encode());
    itxn::field_application_args(bu.arc4_encode());
    itxn::field_fee(0);
    itxn::submit();
    arc4::abi_return::<(String, Bytes, u64, BigUInt)>()
}

#[puya_macros::contract]
pub struct Greeter;

#[puya_macros::contract]
impl Greeter {
    #[puya_macros::method]
    pub fn test_is_a_b(&self, a: Bytes, b: Bytes, app: AppId) {
        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::is_a_b))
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
        let _ = call_echo(app, "typed + ignore");
        assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: typed + ignore"),
        );

        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo))
            .args((arc4::String::from_str("untyped + ignore"),))
            .submit();
        assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: untyped + ignore"),
        );

        let res = call_echo(app, "tuple");
        assert(res.native() == String::from_str("echo: tuple"));
        assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: tuple"),
        );

        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo))
            .args((arc4::String::from_str("untyped"),))
            .submit();
        assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: untyped"),
        );
    }

    #[puya_macros::method]
    pub fn test_arg_conversion(&self, app: AppId) {
        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::log))
            .args((arc4::String::from_str("converted1"),))
            .submit();
        assert(itxn::last_log() == Bytes::from_str("converted1"));

        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::log_2))
            .args((2u64,))
            .submit();
        assert(itxn::last_log() == Bytes::from_u64(2));

        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::log_3))
            .args((arc4::UInt512::from_u64(3),))
            .submit();
        assert(itxn::last_log() == Bytes::bzero(56).concat(Bytes::from_u64(3)));

        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::log_4))
            .args((Bytes::from_str("4"),))
            .submit();
        assert(itxn::last_log() == Bytes::from_str("4"));

        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::log_5))
            .args((true,))
            .submit();
        assert(itxn::last_log() == Bytes::from_str("True"));
    }

    #[puya_macros::method]
    pub fn test_15plus_args(&self, app: AppId) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::return_args_after_14th));
        itxn::field_application_args(1u64.arc4_encode());
        itxn::field_application_args(2u64.arc4_encode());
        itxn::field_application_args(3u64.arc4_encode());
        itxn::field_application_args(4u64.arc4_encode());
        itxn::field_application_args(5u64.arc4_encode());
        itxn::field_application_args(6u64.arc4_encode());
        itxn::field_application_args(7u64.arc4_encode());
        itxn::field_application_args(8u64.arc4_encode());
        itxn::field_application_args(9u64.arc4_encode());
        itxn::field_application_args(10u64.arc4_encode());
        itxn::field_application_args(11u64.arc4_encode());
        itxn::field_application_args(12u64.arc4_encode());
        itxn::field_application_args(13u64.arc4_encode());
        itxn::field_application_args(14u64.arc4_encode());
        let tail = (
            15u8,
            16u8,
            17u8,
            18u8,
            (0xDEu8, 0xADu8, 0xBEu8, 0xEFu8),
            20u8,
        )
            .arc4_encode();
        itxn::field_application_args(tail);
        itxn::field_fee(0);
        itxn::submit();
        let res = arc4::abi_return::<DynamicBytes>();
        assert(res.native() == Bytes::from_slice(puya_macros::hex!("0F101112DEADBEEF14")));
    }

    #[puya_macros::method]
    pub fn test_void(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::log);
        AbiCall::new(app, sel)
            .args((String::from_str("World1"),))
            .submit();
        assert(itxn::last_log() == Bytes::from_str("World1"));
        AbiCall::new(app, sel)
            .args((String::from_str("World2"),))
            .submit();
        assert(itxn::last_log() == Bytes::from_str("World2"));
        AbiCall::new(app, sel)
            .args((arc4::String::from_str("World3"),))
            .submit();
        assert(itxn::last_log() == Bytes::from_str("World3"));
        AbiCall::new(app, sel)
            .args((String::from_str("World4"),))
            .submit();
        assert(itxn::last_log() == Bytes::from_str("World4"));
    }

    #[puya_macros::method]
    pub fn test_ref_types(&self, app: AppId, asset: AssetId) {
        let app_addr = global::current_application_address();
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::log_6));
        itxn::field_application_args(asset.arc4_encode());
        itxn::field_application_args(app_addr.arc4_encode());
        itxn::field_application_args(app.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        assert(
            itxn::last_log()
                == asset
                    .name()
                    .concat(app_addr.as_bytes())
                    .concat(app.address().as_bytes()),
        );
    }

    #[puya_macros::method]
    pub fn test_account_to_address(&self, app: AppId) {
        let app_addr = global::current_application_address();
        AbiCall::new(app, puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::log_7))
            .args((app_addr,))
            .submit();
        assert(itxn::last_log() == app_addr.as_bytes());
    }

    #[puya_macros::method]
    pub fn test_native_string(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_native_string);
        let r1 = AbiCall::new(app, sel)
            .args((String::from_str("s"),))
            .submit_ret::<String>();
        assert(r1 == String::from_str("echo: s"));
        let r2 = AbiCall::new(app, sel)
            .args((String::from_str("s"),))
            .submit_ret::<String>();
        assert(r2 == r1);
        let r3 = AbiCall::new(app, sel)
            .args((arc4::String::from_str("s"),))
            .submit_ret::<String>();
        assert(r3 == r1);
    }

    #[puya_macros::method]
    pub fn test_native_bytes(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_native_bytes);
        let r1 = AbiCall::new(app, sel)
            .args((Bytes::from_str("b"),))
            .submit_ret::<Bytes>();
        assert(r1 == Bytes::from_str("echo: b"));
        let r2 = AbiCall::new(app, sel)
            .args((Bytes::from_str("b"),))
            .submit_ret::<Bytes>();
        assert(r2 == r1);
        let r3 = AbiCall::new(app, sel)
            .args((DynamicBytes::new(Bytes::from_str("b")),))
            .submit_ret::<Bytes>();
        assert(r3 == r1);
    }

    #[puya_macros::method]
    pub fn test_native_uint64(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_native_uint64);
        let r1 = AbiCall::new(app, sel).args((1u64,)).submit_ret::<u64>();
        assert(r1 == 2);
        let r2 = AbiCall::new(app, sel).args((1u64,)).submit_ret::<u64>();
        assert(r2 == r1);
        let r3 = AbiCall::new(app, sel)
            .args((arc4::UInt64::from_u64(1),))
            .submit_ret::<u64>();
        assert(r3 == r1);
    }

    #[puya_macros::method]
    pub fn test_native_biguint(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_native_biguint);
        let r1 = AbiCall::new(app, sel)
            .args((BigUInt::from_u64(2),))
            .submit_ret::<BigUInt>();
        assert(r1 == BigUInt::from_u64(3));
        let r2 = AbiCall::new(app, sel)
            .args((BigUInt::from_u64(2),))
            .submit_ret::<BigUInt>();
        assert(r2 == r1);
        let r3 = AbiCall::new(app, sel)
            .args((arc4::UInt512::from_u64(2),))
            .submit_ret::<BigUInt>();
        assert(r3 == r1);
    }

    #[puya_macros::method]
    pub fn test_native_tuple(&self, app: AppId) {
        let r1 = call_native_tuple(
            app,
            String::from_str("s1"),
            Bytes::from_str("b1"),
            1,
            BigUInt::from_u64(2),
        );
        assert(r1.0 == String::from_str("echo: s1"));
        assert(r1.1 == Bytes::from_str("echo: b1"));
        assert(r1.2 == 2);
        assert(r1.3 == BigUInt::from_u64(3));
        let r2 = call_native_tuple(
            app,
            String::from_str("s1"),
            Bytes::from_str("b1"),
            1,
            BigUInt::from_u64(2),
        );
        assert(r1 == r2);
    }

    #[puya_macros::method]
    pub fn test_nested_tuples(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_nested_tuple);
        let r = AbiCall::new(app, sel)
            .args((
                (
                    (String::from_str("s1"), arc4::String::from_str("s2")),
                    (1u64, arc4::UInt64::from_u64(2), Bytes::from_str("3")),
                ),
            ))
            .submit_ret::<((String, arc4::String), (u64, arc4::UInt64, Bytes))>();
        assert(r.0.0 == String::from_str("echo: s1"));
        assert(r.0.1.native() == String::from_str("echo: s2"));
        assert(r.1.0 == 2);
        assert(r.1.1.as_u64() == 3);
        assert(r.1.2 == Bytes::from_str("echo: 3"));
    }

    #[puya_macros::method]
    pub fn test_no_args(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::no_args);
        let r1 = AbiCall::new(app, sel).submit_ret::<u64>();
        assert(r1 == 42);
        let r2 = AbiCall::new(app, sel).submit_ret::<arc4::UInt64>();
        assert(r2.as_u64() == 42);
        let _ = AbiCall::new(app, sel).submit_ret::<u64>();
        assert(arc4::from_log::<u64>(itxn::last_log()) == 42);
    }

    #[puya_macros::method]
    pub fn test_named_tuples(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::logs_are_equal);
        let m1 = LogMessage {
            level: 1,
            message: String::from_str("log 1"),
        };
        let m2 = LogMessage {
            level: 2,
            message: String::from_str("log 2"),
        };
        assert(AbiCall::new(app, sel).args((m1, m1)).submit_ret::<bool>());
        assert(!AbiCall::new(app, sel).args((m2, m1)).submit_ret::<bool>());
    }

    #[puya_macros::method]
    pub fn test_arc4_struct(&self, app: AppId) {
        let log_s = LogStruct {
            level: arc4::UInt64::from_u64(1),
            message: arc4::String::from_str("log 1"),
        };
        let res = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<TypedAbiCallGreeterAbiMarker as TypedAbiCallGreeterAbi>::echo_log_struct),
        )
        .args((log_s,))
        .submit_ret::<LogStruct>();
        assert(res == log_s);
        assert(arc4::from_log::<LogStruct>(itxn::last_log()) == log_s);
    }

    #[puya_macros::method]
    pub fn test_resource_encoding(&self, app_to_call: AppId, asset: AssetId) {
        let app = global::current_application_id();
        let acc = global::current_application_address();
        assert(call_resource_by_index(app_to_call, asset, app, acc) == (asset, app, acc));
        assert(call_resource_by_value(app_to_call, asset, app, acc) == (asset, app, acc));
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait TypedAbiCallGreeterAbi {
    #[puya_sdk::method(name = "echo")]
    fn echo(&self, arg0: puya_sdk::String) -> puya_sdk::String;
    #[puya_sdk::method(name = "echo_resource_by_index", resource_encoding = "index")]
    fn echo_resource_by_index(&self, arg0: puya_sdk::AssetId, arg1: puya_sdk::AppId, arg2: puya_sdk::Address) -> (u64, u64, puya_sdk::Address);
    #[puya_sdk::method(name = "echo_resource_by_value")]
    fn echo_resource_by_value(&self, arg0: u64, arg1: u64, arg2: puya_sdk::Address) -> (u64, u64, puya_sdk::Address);
    #[puya_sdk::method(name = "echo_native_tuple")]
    fn echo_native_tuple(&self, arg0: puya_sdk::String, arg1: puya_sdk::Bytes, arg2: u64, arg3: puya_sdk::BigUInt) -> (puya_sdk::String, puya_sdk::Bytes, u64, puya_sdk::BigUInt);
    #[puya_sdk::method(name = "is_a_b")]
    fn is_a_b(&self, arg0: puya_sdk::Bytes, arg1: puya_sdk::Bytes);
    #[puya_sdk::method(name = "log")]
    fn log(&self, arg0: puya_sdk::String);
    #[puya_sdk::method(name = "log")]
    fn log_2(&self, arg0: u64);
    #[puya_sdk::method(name = "log")]
    fn log_3(&self, arg0: puya_sdk::BigUInt);
    #[puya_sdk::method(name = "log")]
    fn log_4(&self, arg0: puya_sdk::Bytes);
    #[puya_sdk::method(name = "log")]
    fn log_5(&self, arg0: bool);
    #[puya_sdk::method(name = "return_args_after_14th")]
    fn return_args_after_14th(&self, arg0: u64, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64, arg6: u64, arg7: u64, arg8: u64, arg9: u64, arg10: u64, arg11: u64, arg12: u64, arg13: u64, arg14: u8, arg15: u8, arg16: u8, arg17: u8, arg18: (u8, u8, u8, u8), arg19: u8) -> puya_sdk::Bytes;
    #[puya_sdk::method(name = "log")]
    fn log_6(&self, arg0: u64, arg1: puya_sdk::Address, arg2: u64);
    #[puya_sdk::method(name = "log")]
    fn log_7(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "echo_native_string")]
    fn echo_native_string(&self, arg0: puya_sdk::String) -> puya_sdk::String;
    #[puya_sdk::method(name = "echo_native_bytes")]
    fn echo_native_bytes(&self, arg0: puya_sdk::Bytes) -> puya_sdk::Bytes;
    #[puya_sdk::method(name = "echo_native_uint64")]
    fn echo_native_uint64(&self, arg0: u64) -> u64;
    #[puya_sdk::method(name = "echo_native_biguint")]
    fn echo_native_biguint(&self, arg0: puya_sdk::BigUInt) -> puya_sdk::BigUInt;
    #[puya_sdk::method(name = "echo_nested_tuple")]
    fn echo_nested_tuple(&self, arg0: ((puya_sdk::String, puya_sdk::String), (u64, u64, puya_sdk::Bytes))) -> ((puya_sdk::String, puya_sdk::String), (u64, u64, puya_sdk::Bytes));
    #[puya_sdk::method(name = "no_args")]
    fn no_args(&self) -> u64;
    #[puya_sdk::method(name = "logs_are_equal")]
    fn logs_are_equal(&self, arg0: (u64, puya_sdk::String), arg1: (u64, puya_sdk::String)) -> bool;
    #[puya_sdk::method(name = "echo_log_struct")]
    fn echo_log_struct(&self, arg0: (u64, puya_sdk::String)) -> (u64, puya_sdk::String);
}

#[allow(dead_code, non_camel_case_types)]
struct TypedAbiCallGreeterAbiMarker;
impl TypedAbiCallGreeterAbi for TypedAbiCallGreeterAbiMarker {}

