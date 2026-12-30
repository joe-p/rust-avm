//! Port of Akita's `TestCloseOutPlugin` (`arc58/plugins/test-close-out/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{Address, AppId, AssetId, TxnType, itxn};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(name = "TestCloseOutPlugin")]
pub struct TestCloseOutPlugin {}

#[puya_sdk::contract(name = "TestCloseOutPlugin")]
impl TestCloseOutPlugin {
    #[puya_sdk::method]
    pub fn closeOutAlgo(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        receiver: Address,
        amount: u64,
        closeTo: Address,
    ) {
        let sender = get_spending_account(wallet);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(sender);
        itxn::field_receiver(receiver);
        itxn::field_amount(amount);
        itxn::field_close_remainder_to(closeTo);
        itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn closeOutAsset(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        asset: AssetId,
        receiver: Address,
        assetCloseTo: Address,
    ) {
        let sender = get_spending_account(wallet);
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_sender(sender);
        itxn::field_asset_receiver(receiver);
        itxn::field_asset_amount(0);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_close_to(assetCloseTo);
        itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }
}
