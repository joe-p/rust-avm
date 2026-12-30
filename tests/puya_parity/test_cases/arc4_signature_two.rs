#![no_std]

use puya_sdk::arc4::{Address, Bool, UFixed, UInt32, UInt64};
use puya_sdk::gtxn::{AppCallTxn, PaymentTxn};
use puya_sdk::{AppId, AssetId, Bytes, DynamicArray, FixedBytes, StaticArray, contract, method};

#[contract]
pub struct ContractTwo;

#[contract]
impl ContractTwo {
    #[method(name = "renamed_some_method")]
    pub fn some_method(&self) {}

    #[method]
    pub fn test(&self) -> bool {
        puya_sdk::arc4::method_selector(<TestCasesArc4SignatureTwoAbiMarker as TestCasesArc4SignatureTwoAbi>::some_method)
            == puya_sdk::arc4::method_selector(<TestCasesArc4SignatureTwoAbiMarker as TestCasesArc4SignatureTwoAbi>::some_method)
    }

    #[method(resource_encoding = "index")]
    pub fn reference_types_index(
        &self,
        _pay: PaymentTxn,
        _asset: AssetId,
        _account: Address,
        _app: AppId,
        _app_txn: AppCallTxn,
    ) {
    }

    #[method(resource_encoding = "value")]
    pub fn reference_types_value(
        &self,
        _pay: PaymentTxn,
        _asset: AssetId,
        _account: Address,
        _app: AppId,
        _app_txn: AppCallTxn,
    ) {
    }

    #[method(resource_encoding = "index")]
    #[allow(clippy::type_complexity)]
    pub fn test_tuple(
        &self,
        t: (
            UInt64,
            UFixed<64, 10>,
            StaticArray<AssetId, 3>,
            DynamicArray<UInt32>,
            Bool,
            Address,
            FixedBytes<16>,
        ),
    ) -> (
        UInt64,
        UFixed<64, 10>,
        StaticArray<AssetId, 3>,
        DynamicArray<UInt32>,
        Bool,
        Address,
        FixedBytes<16>,
    ) {
        t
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
pub trait TestCasesArc4SignatureTwoAbi {
    #[puya_sdk::method(name = "some_method")]
    fn some_method(&self) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct TestCasesArc4SignatureTwoAbiMarker;
impl TestCasesArc4SignatureTwoAbi for TestCasesArc4SignatureTwoAbiMarker {}

