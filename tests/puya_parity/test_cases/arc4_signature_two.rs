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
        Bytes::from_slice(puya_sdk::selector!("some_method()uint64"))
            == Bytes::from_slice(puya_sdk::selector!("some_method()uint64"))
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
