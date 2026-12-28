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
    itxn::field_application_args(Bytes::from_slice(avm_macros::selector!(
        "echo_resource_by_index(asset,application,account)(uint64,uint64,address)"
    )));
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
    itxn::field_application_args(Bytes::from_slice(avm_macros::selector!(
        "echo_resource_by_value(uint64,uint64,address)(uint64,uint64,address)"
    )));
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
    bu: UInt512,
) -> (String, Bytes, u64, UInt512) {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app);
    itxn::field_application_args(Bytes::from_slice(avm_macros::selector!(
        "echo_native_tuple(string,byte[],uint64,uint512)(string,byte[],uint64,uint512)"
    )));
    itxn::field_application_args(s.arc4_encode());
    itxn::field_application_args(b.arc4_encode());
    itxn::field_application_args(u.arc4_encode());
    itxn::field_application_args(bu.arc4_encode());
    itxn::field_fee(0);
    itxn::submit();
    arc4::abi_return::<(String, Bytes, u64, UInt512)>()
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
        let _ = call_echo(app, "typed + ignore");
        avm_sdk::assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: typed + ignore"),
        );

        arc4::abi_call_1(
            app,
            avm_macros::selector!("echo(string)string"),
            arc4::String::from_str("untyped + ignore"),
        );
        avm_sdk::assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: untyped + ignore"),
        );

        let res = call_echo(app, "tuple");
        avm_sdk::assert(res.native() == String::from_str("echo: tuple"));
        avm_sdk::assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: tuple"),
        );

        arc4::abi_call_1(
            app,
            avm_macros::selector!("echo(string)string"),
            arc4::String::from_str("untyped"),
        );
        avm_sdk::assert(
            arc4::from_log::<arc4::String>(itxn::last_log()).native()
                == String::from_str("echo: untyped"),
        );
    }

    #[avm_macros::method]
    pub fn test_arg_conversion(&self, app: AppId) {
        arc4::abi_call_1(
            app,
            avm_macros::selector!("log(string)void"),
            arc4::String::from_str("converted1"),
        );
        avm_sdk::assert(itxn::last_log() == Bytes::from_str("converted1"));

        arc4::abi_call_1(app, avm_macros::selector!("log(uint64)void"), 2u64);
        avm_sdk::assert(itxn::last_log() == Bytes::from_u64(2));

        arc4::abi_call_1(
            app,
            avm_macros::selector!("log(uint512)void"),
            arc4::UInt512::from_u64(3),
        );
        avm_sdk::assert(itxn::last_log() == Bytes::bzero(56).concat(Bytes::from_u64(3)));

        arc4::abi_call_1(
            app,
            avm_macros::selector!("log(byte[])void"),
            Bytes::from_str("4"),
        );
        avm_sdk::assert(itxn::last_log() == Bytes::from_str("4"));

        arc4::abi_call_1(app, avm_macros::selector!("log(bool)void"), true);
        avm_sdk::assert(itxn::last_log() == Bytes::from_str("True"));
    }

    #[avm_macros::method]
    pub fn test_15plus_args(&self, app: AppId) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app);
        itxn::field_application_args(Bytes::from_slice(avm_macros::selector!(
            "return_args_after_14th(uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint8,uint8,uint8,uint8,(uint8,uint8,uint8,uint8),uint8)byte[]"
        )));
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
        avm_sdk::assert(res.native() == Bytes::from_slice(avm_macros::hex!("0F101112DEADBEEF14")));
    }

    #[avm_macros::method]
    pub fn test_void(&self, app: AppId) {
        let sel = avm_macros::selector!("log(string)void");
        arc4::abi_call_1(app, sel, String::from_str("World1"));
        avm_sdk::assert(itxn::last_log() == Bytes::from_str("World1"));
        arc4::abi_call_1(app, sel, String::from_str("World2"));
        avm_sdk::assert(itxn::last_log() == Bytes::from_str("World2"));
        arc4::abi_call_1(app, sel, arc4::String::from_str("World3"));
        avm_sdk::assert(itxn::last_log() == Bytes::from_str("World3"));
        arc4::abi_call_1(app, sel, String::from_str("World4"));
        avm_sdk::assert(itxn::last_log() == Bytes::from_str("World4"));
    }

    #[avm_macros::method]
    pub fn test_ref_types(&self, app: AppId, asset: AssetId) {
        let app_addr = global::current_application_address();
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app);
        itxn::field_application_args(Bytes::from_slice(avm_macros::selector!(
            "log(uint64,address,uint64)void"
        )));
        itxn::field_application_args(asset.arc4_encode());
        itxn::field_application_args(app_addr.arc4_encode());
        itxn::field_application_args(app.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        avm_sdk::assert(
            itxn::last_log()
                == asset
                    .name()
                    .concat(app_addr.as_bytes())
                    .concat(app.address().as_bytes()),
        );
    }

    #[avm_macros::method]
    pub fn test_account_to_address(&self, app: AppId) {
        let app_addr = global::current_application_address();
        arc4::abi_call_1(app, avm_macros::selector!("log(address)void"), app_addr);
        avm_sdk::assert(itxn::last_log() == app_addr.as_bytes());
    }

    #[avm_macros::method]
    pub fn test_native_string(&self, app: AppId) {
        let sel = avm_macros::selector!("echo_native_string(string)string");
        let r1 = arc4::abi_call_1_ret::<String, String>(app, sel, String::from_str("s"));
        avm_sdk::assert(r1 == String::from_str("echo: s"));
        let r2 = arc4::abi_call_1_ret::<String, String>(app, sel, String::from_str("s"));
        avm_sdk::assert(r2 == r1);
        let r3 = arc4::abi_call_1_ret::<arc4::String, String>(app, sel, arc4::String::from_str("s"));
        avm_sdk::assert(r3 == r1);
    }

    #[avm_macros::method]
    pub fn test_native_bytes(&self, app: AppId) {
        let sel = avm_macros::selector!("echo_native_bytes(byte[])byte[]");
        let r1 = arc4::abi_call_1_ret::<Bytes, Bytes>(app, sel, Bytes::from_str("b"));
        avm_sdk::assert(r1 == Bytes::from_str("echo: b"));
        let r2 = arc4::abi_call_1_ret::<Bytes, Bytes>(app, sel, Bytes::from_str("b"));
        avm_sdk::assert(r2 == r1);
        let r3 = arc4::abi_call_1_ret::<DynamicBytes, Bytes>(
            app,
            sel,
            DynamicBytes::new(Bytes::from_str("b")),
        );
        avm_sdk::assert(r3 == r1);
    }

    #[avm_macros::method]
    pub fn test_native_uint64(&self, app: AppId) {
        let sel = avm_macros::selector!("echo_native_uint64(uint64)uint64");
        let r1 = arc4::abi_call_1_ret::<u64, u64>(app, sel, 1);
        avm_sdk::assert(r1 == 2);
        let r2 = arc4::abi_call_1_ret::<u64, u64>(app, sel, 1);
        avm_sdk::assert(r2 == r1);
        let r3 = arc4::abi_call_1_ret::<arc4::UInt64, u64>(app, sel, arc4::UInt64::from_u64(1));
        avm_sdk::assert(r3 == r1);
    }

    #[avm_macros::method]
    pub fn test_native_biguint(&self, app: AppId) {
        let sel = avm_macros::selector!("echo_native_biguint(uint512)uint512");
        let r1 = arc4::abi_call_1_ret::<UInt512, UInt512>(app, sel, UInt512::from_u64(2));
        avm_sdk::assert(r1 == UInt512::from_u64(3));
        let r2 = arc4::abi_call_1_ret::<UInt512, UInt512>(app, sel, UInt512::from_u64(2));
        avm_sdk::assert(r2 == r1);
        let r3 =
            arc4::abi_call_1_ret::<arc4::UInt512, UInt512>(app, sel, arc4::UInt512::from_u64(2));
        avm_sdk::assert(r3 == r1);
    }

    #[avm_macros::method]
    pub fn test_native_tuple(&self, app: AppId) {
        let r1 = call_native_tuple(
            app,
            String::from_str("s1"),
            Bytes::from_str("b1"),
            1,
            UInt512::from_u64(2),
        );
        avm_sdk::assert(r1.0 == String::from_str("echo: s1"));
        avm_sdk::assert(r1.1 == Bytes::from_str("echo: b1"));
        avm_sdk::assert(r1.2 == 2);
        avm_sdk::assert(r1.3 == UInt512::from_u64(3));
        let r2 = call_native_tuple(
            app,
            String::from_str("s1"),
            Bytes::from_str("b1"),
            1,
            UInt512::from_u64(2),
        );
        avm_sdk::assert(r1 == r2);
    }

    #[avm_macros::method]
    pub fn test_nested_tuples(&self, app: AppId) {
        let sel = avm_macros::selector!(
            "echo_nested_tuple(((string,string),(uint64,uint64,byte[])))((string,string),(uint64,uint64,byte[]))"
        );
        let r = arc4::abi_call_1_ret::<
            ((String, arc4::String), (u64, arc4::UInt64, Bytes)),
            ((String, arc4::String), (u64, arc4::UInt64, Bytes)),
        >(
            app,
            sel,
            (
                (String::from_str("s1"), arc4::String::from_str("s2")),
                (1, arc4::UInt64::from_u64(2), Bytes::from_str("3")),
            ),
        );
        avm_sdk::assert(r.0.0 == String::from_str("echo: s1"));
        avm_sdk::assert(r.0.1.native() == String::from_str("echo: s2"));
        avm_sdk::assert(r.1.0 == 2);
        avm_sdk::assert(r.1.1.as_u64() == 3);
        avm_sdk::assert(r.1.2 == Bytes::from_str("echo: 3"));
    }

    #[avm_macros::method]
    pub fn test_no_args(&self, app: AppId) {
        let sel = avm_macros::selector!("no_args()uint64");
        let r1 = arc4::abi_call_0_ret::<u64>(app, sel);
        avm_sdk::assert(r1 == 42);
        let r2 = arc4::abi_call_0_ret::<arc4::UInt64>(app, sel);
        avm_sdk::assert(r2.as_u64() == 42);
        let _ = arc4::abi_call_0_ret::<u64>(app, sel);
        avm_sdk::assert(arc4::from_log::<u64>(itxn::last_log()) == 42);
    }

    #[avm_macros::method]
    pub fn test_named_tuples(&self, app: AppId) {
        let sel = avm_macros::selector!("logs_are_equal((uint64,string),(uint64,string))bool");
        let m1 = LogMessage {
            level: 1,
            message: String::from_str("log 1"),
        };
        let m2 = LogMessage {
            level: 2,
            message: String::from_str("log 2"),
        };
        avm_sdk::assert(arc4::abi_call_2_ret::<LogMessage, LogMessage, bool>(
            app, sel, m1, m1,
        ));
        avm_sdk::assert(!arc4::abi_call_2_ret::<LogMessage, LogMessage, bool>(
            app, sel, m2, m1,
        ));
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
        avm_sdk::assert(arc4::from_log::<LogStruct>(itxn::last_log()) == log_s);
    }

    #[avm_macros::method]
    pub fn test_resource_encoding(&self, app_to_call: AppId, asset: AssetId) {
        let app = global::current_application_id();
        let acc = global::current_application_address();
        avm_sdk::assert(call_resource_by_index(app_to_call, asset, app, acc) == (asset, app, acc));
        avm_sdk::assert(call_resource_by_value(app_to_call, asset, app, acc) == (asset, app, acc));
    }
}
