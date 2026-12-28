#![no_std]

use avm_sdk::arc4::{Address, Bool, UFixed, UInt32, UInt64};
use avm_sdk::gtxn::{AppCallTxn, PaymentTxn};
use avm_sdk::{AppId, AssetId, Bytes, DynamicArray, FixedBytes, StaticArray, contract, method};

#[contract]
pub struct ContractOne;

#[contract]
impl ContractOne {
    #[method]
    pub fn some_method(&self) -> Bytes {
        Bytes::from_slice(avm_sdk::selector!("renamed_some_method()void"))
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
        avm_sdk::assert(
            Bytes::from_slice(avm_sdk::selector!(
                "reference_types_index(pay,asset,account,application,appl)void"
            ))
            .len()
                == 4,
        );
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
        avm_sdk::assert(
            Bytes::from_slice(avm_sdk::selector!(
                "reference_types_value(pay,uint64,address,uint64,appl)void"
            ))
            .len()
                == 4,
        );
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
    avm_sdk::abort()
}
