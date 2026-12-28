#![no_std]

use avm_sdk::{
    AppId, Arc4Codec, Array, Bytes, FixedArray, OnCompletion, String, TxnType, arc4, itxn,
    size_of, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedStruct {
    pub a: u64,
    pub b: u64,
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NestedStruct {
    pub fixed: FixedStruct,
    pub c: u64,
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct DynamicStruct {
    pub a: u64,
    pub b: u64,
    pub c: Bytes,
    pub d: String,
    pub e: Array<FixedStruct>,
}

type FixedStruct3 = FixedArray<FixedStruct, 3>;

const CALL_ME_APPROVAL: &[u8] = avm_macros::base64!("C4EBQw==");
const CALL_ME_CLEAR: &[u8] = avm_macros::base64!("C4EBQw==");

#[inline(always)]
fn create_call_me() -> AppId {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_approval_program_pages(Bytes::from_slice(CALL_ME_APPROVAL));
    itxn::field_clear_state_program_pages(Bytes::from_slice(CALL_ME_CLEAR));
    itxn::field_global_num_byte_slice(5);
    itxn::field_fee(0);
    itxn::submit();
    itxn::created_application_id()
}

#[inline(always)]
fn delete_call_me(app: AppId) {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app);
    itxn::field_on_completion(OnCompletion::DeleteApplication);
    itxn::field_application_args(Bytes::from_slice(avm_macros::selector!("delete()void")));
    itxn::field_fee(0);
    itxn::submit();
}

#[avm_macros::contract]
pub struct TestAbiCall;

#[avm_macros::contract]
impl TestAbiCall {
    #[avm_macros::method]
    pub fn test_fixed_struct(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();

        let s1 = FixedStruct { a: n + 1, b: n + 2 };
        arc4::abi_call_1(
            app,
            avm_macros::selector!("fixed_struct_arg((uint64,uint64))void"),
            s1,
        );
        let r1 = arc4::abi_call_0_ret::<FixedStruct>(
            app,
            avm_macros::selector!("fixed_struct_ret()(uint64,uint64)"),
        );
        avm_sdk::assert(r1 == s1);

        let s2 = FixedStruct { a: n + 2, b: n + 3 };
        arc4::abi_call_1(
            app,
            avm_macros::selector!("fixed_struct_arg((uint64,uint64))void"),
            s2,
        );
        let r2 = arc4::abi_call_0_ret::<FixedStruct>(
            app,
            avm_macros::selector!("fixed_struct_ret()(uint64,uint64)"),
        );
        avm_sdk::assert(r2 == s2);

        delete_call_me(app);
    }

    #[avm_macros::method]
    pub fn test_nested_struct(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();

        let s1 = NestedStruct {
            fixed: FixedStruct { a: n + 1, b: n + 2 },
            c: n + 3,
        };
        arc4::abi_call_1(
            app,
            avm_macros::selector!("nested_struct_arg(((uint64,uint64),uint64))void"),
            s1,
        );
        let r1 = arc4::abi_call_0_ret::<NestedStruct>(
            app,
            avm_macros::selector!("nested_struct_ret()((uint64,uint64),uint64)"),
        );
        avm_sdk::assert(r1 == s1);

        let s2 = NestedStruct {
            fixed: FixedStruct { a: n + 2, b: n + 3 },
            c: n + 4,
        };
        arc4::abi_call_1(
            app,
            avm_macros::selector!("nested_struct_arg(((uint64,uint64),uint64))void"),
            s2,
        );
        let r2 = arc4::abi_call_0_ret::<NestedStruct>(
            app,
            avm_macros::selector!("nested_struct_ret()((uint64,uint64),uint64)"),
        );
        avm_sdk::assert(r2 == s2);

        delete_call_me(app);
    }

    #[avm_macros::method]
    pub fn test_dynamic_struct(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();
        let fs = FixedStruct { a: n + 1, b: n + 2 };

        let mut e1 = Array::<FixedStruct>::new();
        e1.push(fs);
        let s1 = DynamicStruct {
            a: n + 1,
            b: n + 2,
            c: Bytes::from_u64(n + 3),
            d: String::from_str("Hello"),
            e: e1,
        };
        arc4::abi_call_1(
            app,
            avm_macros::selector!(
                "dynamic_struct_arg((uint64,uint64,byte[],string,(uint64,uint64)[]))void"
            ),
            s1,
        );
        let r1 = arc4::abi_call_0_ret::<DynamicStruct>(
            app,
            avm_macros::selector!(
                "dynamic_struct_ret()(uint64,uint64,byte[],string,(uint64,uint64)[])"
            ),
        );
        avm_sdk::assert(r1 == s1);

        let mut e2 = Array::<FixedStruct>::new();
        e2.push(fs);
        let s2 = DynamicStruct {
            a: n + 2,
            b: n + 3,
            c: Bytes::from_u64(n + 4),
            d: String::from_str("Hello"),
            e: e2,
        };
        arc4::abi_call_1(
            app,
            avm_macros::selector!(
                "dynamic_struct_arg((uint64,uint64,byte[],string,(uint64,uint64)[]))void"
            ),
            s2,
        );
        let r2 = arc4::abi_call_0_ret::<DynamicStruct>(
            app,
            avm_macros::selector!(
                "dynamic_struct_ret()(uint64,uint64,byte[],string,(uint64,uint64)[])"
            ),
        );
        avm_sdk::assert(r2 == s2);

        delete_call_me(app);
    }

    #[avm_macros::method]
    pub fn test_fixed_array(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();

        let fs1 = FixedStruct { a: n + 1, b: n + 2 };
        let arr1 = FixedStruct3::full(fs1);
        arc4::abi_call_1(
            app,
            avm_macros::selector!("fixed_arr_arg((uint64,uint64)[3])void"),
            arr1,
        );
        let r1 = arc4::abi_call_0_ret::<FixedStruct3>(
            app,
            avm_macros::selector!("fixed_arr_ret()(uint64,uint64)[3]"),
        );
        avm_sdk::assert(r1 == arr1);

        let fs2 = FixedStruct { a: n + 2, b: n + 3 };
        let arr2 = FixedStruct3::full(fs2);
        arc4::abi_call_1(
            app,
            avm_macros::selector!("fixed_arr_arg((uint64,uint64)[3])void"),
            arr2,
        );
        let r2 = arc4::abi_call_0_ret::<FixedStruct3>(
            app,
            avm_macros::selector!("fixed_arr_ret()(uint64,uint64)[3]"),
        );
        avm_sdk::assert(r2 == arr2);

        delete_call_me(app);
    }

    #[avm_macros::method]
    pub fn test_native_array(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();

        let fs1 = FixedStruct { a: n + 1, b: n + 2 };
        let mut arr1 = Array::<FixedStruct>::new();
        arr1.push(fs1);
        arr1.push(fs1);
        arr1.push(fs1);
        arc4::abi_call_1(
            app,
            avm_macros::selector!("native_arr_arg((uint64,uint64)[])void"),
            arr1,
        );
        let r1 = arc4::abi_call_0_ret::<Array<FixedStruct>>(
            app,
            avm_macros::selector!("native_arr_ret()(uint64,uint64)[]"),
        );
        avm_sdk::assert(r1 == arr1);

        let fs2 = FixedStruct { a: n + 2, b: n + 3 };
        let mut arr2 = Array::<FixedStruct>::new();
        arr2.push(fs2);
        arr2.push(fs2);
        arr2.push(fs2);
        arc4::abi_call_1(
            app,
            avm_macros::selector!("native_arr_arg((uint64,uint64)[])void"),
            arr2,
        );
        let r2 = arc4::abi_call_0_ret::<Array<FixedStruct>>(
            app,
            avm_macros::selector!("native_arr_ret()(uint64,uint64)[]"),
        );
        avm_sdk::assert(r2 == arr2);

        delete_call_me(app);
    }

    #[avm_macros::method]
    pub fn test_log(&self) {
        let app = create_call_me();

        let fs = FixedStruct::arc4_default();
        arc4::abi_call_1(
            app,
            avm_macros::selector!("fixed_struct_arg((uint64,uint64))void"),
            fs,
        );
        let ns = NestedStruct::arc4_default();
        arc4::abi_call_1(
            app,
            avm_macros::selector!("nested_struct_arg(((uint64,uint64),uint64))void"),
            ns,
        );
        let ds = DynamicStruct {
            a: 0,
            b: 0,
            c: Bytes::empty(),
            d: String::empty(),
            e: Array::<FixedStruct>::new(),
        };
        arc4::abi_call_1(
            app,
            avm_macros::selector!(
                "dynamic_struct_arg((uint64,uint64,byte[],string,(uint64,uint64)[]))void"
            ),
            ds,
        );
        let fa = FixedStruct3::arc4_default();
        arc4::abi_call_1(
            app,
            avm_macros::selector!("fixed_arr_arg((uint64,uint64)[3])void"),
            fa,
        );
        let na = Array::<FixedStruct>::new();
        arc4::abi_call_1(
            app,
            avm_macros::selector!("native_arr_arg((uint64,uint64)[])void"),
            na,
        );

        arc4::abi_call_0(app, avm_macros::selector!("log_it()void"));
        avm_sdk::assert(itxn::num_logs() == 5);
        avm_sdk::assert(itxn::log(0) == Bytes::bzero(size_of::<FixedStruct>()));
        avm_sdk::assert(itxn::log(1) == Bytes::bzero(size_of::<NestedStruct>()));
        let dyn_len = size_of::<u64>() * 2 + 2 * 3 + 2 * 3;
        avm_sdk::assert(itxn::log(2).len() == dyn_len);
        avm_sdk::assert(itxn::log(3) == Bytes::bzero(size_of::<FixedStruct3>()));
        avm_sdk::assert(itxn::log(4) == Bytes::bzero(2));

        delete_call_me(app);
    }
}
