#![no_std]

use puya_sdk::arc4::AbiCall;
use puya_sdk::{
    AppId, Arc4Codec, Array, Bytes, FixedArray, OnCompletion, String, TxnType, assert, itxn,
    size_of, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedStruct {
    pub a: u64,
    pub b: u64,
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NestedStruct {
    pub fixed: FixedStruct,
    pub c: u64,
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct DynamicStruct {
    pub a: u64,
    pub b: u64,
    pub c: Bytes,
    pub d: String,
    pub e: Array<FixedStruct>,
}

type FixedStruct3 = FixedArray<FixedStruct, 3>;

const CALL_ME_APPROVAL: &[u8] = puya_macros::base64!("C4EBQw==");
const CALL_ME_CLEAR: &[u8] = puya_macros::base64!("C4EBQw==");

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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::delete));
    itxn::field_fee(0);
    itxn::submit();
}

#[puya_macros::contract]
pub struct TestAbiCall;

#[puya_macros::contract]
impl TestAbiCall {
    #[puya_macros::method]
    pub fn test_fixed_struct(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();

        let s1 = FixedStruct { a: n + 1, b: n + 2 };
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_struct_arg),
        )
        .args((s1,))
        .submit();
        let r1 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_struct_ret),
        )
        .submit_ret::<FixedStruct>();
        assert(r1 == s1);

        let s2 = FixedStruct { a: n + 2, b: n + 3 };
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_struct_arg),
        )
        .args((s2,))
        .submit();
        let r2 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_struct_ret),
        )
        .submit_ret::<FixedStruct>();
        assert(r2 == s2);

        delete_call_me(app);
    }

    #[puya_macros::method]
    pub fn test_nested_struct(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();

        let s1 = NestedStruct {
            fixed: FixedStruct { a: n + 1, b: n + 2 },
            c: n + 3,
        };
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::nested_struct_arg),
        )
        .args((s1,))
        .submit();
        let r1 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::nested_struct_ret),
        )
        .submit_ret::<NestedStruct>();
        assert(r1 == s1);

        let s2 = NestedStruct {
            fixed: FixedStruct { a: n + 2, b: n + 3 },
            c: n + 4,
        };
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::nested_struct_arg),
        )
        .args((s2,))
        .submit();
        let r2 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::nested_struct_ret),
        )
        .submit_ret::<NestedStruct>();
        assert(r2 == s2);

        delete_call_me(app);
    }

    #[puya_macros::method]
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
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::dynamic_struct_arg),
        )
        .args((s1,))
        .submit();
        let r1 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::dynamic_struct_ret),
        )
        .submit_ret::<DynamicStruct>();
        assert(r1 == s1);

        let mut e2 = Array::<FixedStruct>::new();
        e2.push(fs);
        let s2 = DynamicStruct {
            a: n + 2,
            b: n + 3,
            c: Bytes::from_u64(n + 4),
            d: String::from_str("Hello"),
            e: e2,
        };
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::dynamic_struct_arg),
        )
        .args((s2,))
        .submit();
        let r2 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::dynamic_struct_ret),
        )
        .submit_ret::<DynamicStruct>();
        assert(r2 == s2);

        delete_call_me(app);
    }

    #[puya_macros::method]
    pub fn test_fixed_array(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();

        let fs1 = FixedStruct { a: n + 1, b: n + 2 };
        let arr1 = FixedStruct3::full(fs1);
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_arr_arg),
        )
        .args((arr1,))
        .submit();
        let r1 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_arr_ret),
        )
        .submit_ret::<FixedStruct3>();
        assert(r1 == arr1);

        let fs2 = FixedStruct { a: n + 2, b: n + 3 };
        let arr2 = FixedStruct3::full(fs2);
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_arr_arg),
        )
        .args((arr2,))
        .submit();
        let r2 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_arr_ret),
        )
        .submit_ret::<FixedStruct3>();
        assert(r2 == arr2);

        delete_call_me(app);
    }

    #[puya_macros::method]
    pub fn test_native_array(&self) {
        let app = create_call_me();
        let n = tx::num_app_args();

        let fs1 = FixedStruct { a: n + 1, b: n + 2 };
        let mut arr1 = Array::<FixedStruct>::new();
        arr1.push(fs1);
        arr1.push(fs1);
        arr1.push(fs1);
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::native_arr_arg),
        )
        .args((arr1,))
        .submit();
        let r1 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::native_arr_ret),
        )
        .submit_ret::<Array<FixedStruct>>();
        assert(r1 == arr1);

        let fs2 = FixedStruct { a: n + 2, b: n + 3 };
        let mut arr2 = Array::<FixedStruct>::new();
        arr2.push(fs2);
        arr2.push(fs2);
        arr2.push(fs2);
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::native_arr_arg),
        )
        .args((arr2,))
        .submit();
        let r2 = AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::native_arr_ret),
        )
        .submit_ret::<Array<FixedStruct>>();
        assert(r2 == arr2);

        delete_call_me(app);
    }

    #[puya_macros::method]
    pub fn test_log(&self) {
        let app = create_call_me();

        let fs = FixedStruct::arc4_default();
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_struct_arg),
        )
        .args((fs,))
        .submit();
        let ns = NestedStruct::arc4_default();
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::nested_struct_arg),
        )
        .args((ns,))
        .submit();
        let ds = DynamicStruct {
            a: 0,
            b: 0,
            c: Bytes::empty(),
            d: String::empty(),
            e: Array::<FixedStruct>::new(),
        };
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::dynamic_struct_arg),
        )
        .args((ds,))
        .submit();
        let fa = FixedStruct3::arc4_default();
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::fixed_arr_arg),
        )
        .args((fa,))
        .submit();
        let na = Array::<FixedStruct>::new();
        AbiCall::new(
            app,
            puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::native_arr_arg),
        )
        .args((na,))
        .submit();

        AbiCall::new(app, puya_sdk::arc4::method_selector(<MutableNativeTypesAbiCallAbiMarker as MutableNativeTypesAbiCallAbi>::log_it)).submit();
        assert(itxn::num_logs() == 5);
        assert(itxn::log(0) == Bytes::bzero(size_of::<FixedStruct>()));
        assert(itxn::log(1) == Bytes::bzero(size_of::<NestedStruct>()));
        let dyn_len = size_of::<u64>() * 2 + 2 * 3 + 2 * 3;
        assert(itxn::log(2).len() == dyn_len);
        assert(itxn::log(3) == Bytes::bzero(size_of::<FixedStruct3>()));
        assert(itxn::log(4) == Bytes::bzero(2));

        delete_call_me(app);
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait MutableNativeTypesAbiCallAbi {
    #[puya_sdk::method(name = "delete")]
    fn delete(&self);
    #[puya_sdk::method(name = "fixed_struct_arg")]
    fn fixed_struct_arg(&self, arg0: (u64, u64));
    #[puya_sdk::method(name = "fixed_struct_ret")]
    fn fixed_struct_ret(&self) -> (u64, u64);
    #[puya_sdk::method(name = "nested_struct_arg")]
    fn nested_struct_arg(&self, arg0: ((u64, u64), u64));
    #[puya_sdk::method(name = "nested_struct_ret")]
    fn nested_struct_ret(&self) -> ((u64, u64), u64);
    #[puya_sdk::method(name = "dynamic_struct_arg")]
    fn dynamic_struct_arg(&self, arg0: (u64, u64, puya_sdk::Bytes, puya_sdk::String, puya_sdk::DynamicArray<(u64, u64)>));
    #[puya_sdk::method(name = "dynamic_struct_ret")]
    fn dynamic_struct_ret(&self) -> (u64, u64, puya_sdk::Bytes, puya_sdk::String, puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "fixed_arr_arg")]
    fn fixed_arr_arg(&self, arg0: puya_sdk::FixedArray<(u64, u64), 3>);
    #[puya_sdk::method(name = "fixed_arr_ret")]
    fn fixed_arr_ret(&self) -> puya_sdk::FixedArray<(u64, u64), 3>;
    #[puya_sdk::method(name = "native_arr_arg")]
    fn native_arr_arg(&self, arg0: puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "native_arr_ret")]
    fn native_arr_ret(&self) -> puya_sdk::DynamicArray<(u64, u64)>;
    #[puya_sdk::method(name = "log_it")]
    fn log_it(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct MutableNativeTypesAbiCallAbiMarker;
impl MutableNativeTypesAbiCallAbi for MutableNativeTypesAbiCallAbiMarker {}

