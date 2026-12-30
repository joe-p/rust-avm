#![no_std]

use puya_sdk::{Bytes, assert, contract, method};

#[contract]
pub struct ContractOne;

#[contract]
impl ContractOne {
    #[method]
    pub fn test(&self) {
        assert(
            puya_sdk::arc4::method_selector(<TestCasesArc4SignatureOneAbiMarker as TestCasesArc4SignatureOneAbi>::renamed_some_method)
                == puya_sdk::arc4::method_selector(<TestCasesArc4SignatureOneAbiMarker as TestCasesArc4SignatureOneAbi>::renamed_some_method),
        );
        assert(
            puya_sdk::arc4::method_selector(<TestCasesArc4SignatureOneAbiMarker as TestCasesArc4SignatureOneAbi>::test_tuple) == puya_sdk::arc4::method_selector(<TestCasesArc4SignatureOneAbiMarker as TestCasesArc4SignatureOneAbi>::test_tuple),
        );
    }

    #[method]
    pub fn some_method(&self) -> u64 {
        123
    }

    #[method]
    pub fn test_reference_types(&self) {
        assert(
            puya_sdk::arc4::method_selector(<TestCasesArc4SignatureOneAbiMarker as TestCasesArc4SignatureOneAbi>::reference_types_index) == puya_sdk::arc4::method_selector(<TestCasesArc4SignatureOneAbiMarker as TestCasesArc4SignatureOneAbi>::reference_types_index),
        );
        assert(
            puya_sdk::arc4::method_selector(<TestCasesArc4SignatureOneAbiMarker as TestCasesArc4SignatureOneAbi>::reference_types_value) == puya_sdk::arc4::method_selector(<TestCasesArc4SignatureOneAbiMarker as TestCasesArc4SignatureOneAbi>::reference_types_value),
        );
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait TestCasesArc4SignatureOneAbi {
    #[puya_sdk::method(name = "renamed_some_method")]
    fn renamed_some_method(&self);
    #[puya_sdk::method(name = "test_tuple")]
    fn test_tuple(&self, arg0: (u64, puya_sdk::arc4::UFixed<64, 10>, puya_sdk::FixedArray<puya_sdk::AssetId, 3>, puya_sdk::DynamicArray<u32>, bool, puya_sdk::Address, puya_sdk::FixedBytes<16>)) -> (u64, puya_sdk::arc4::UFixed<64, 10>, puya_sdk::FixedArray<u64, 3>, puya_sdk::DynamicArray<u32>, bool, puya_sdk::Address, puya_sdk::FixedBytes<16>);
    #[puya_sdk::method(name = "reference_types_index", resource_encoding = "index")]
    fn reference_types_index(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::AssetId, arg2: puya_sdk::Address, arg3: puya_sdk::AppId, arg4: puya_sdk::gtxn::AppCallTxn);
    #[puya_sdk::method(name = "reference_types_value")]
    fn reference_types_value(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: puya_sdk::Address, arg3: u64, arg4: puya_sdk::gtxn::AppCallTxn);
}

#[allow(dead_code, non_camel_case_types)]
struct TestCasesArc4SignatureOneAbiMarker;
impl TestCasesArc4SignatureOneAbi for TestCasesArc4SignatureOneAbiMarker {}

