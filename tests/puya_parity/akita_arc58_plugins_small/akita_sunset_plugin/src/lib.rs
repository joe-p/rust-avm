//! Port of Akita's `SunsetPlugin` (`arc58/plugins/sunset/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{
    Address, AppId, Array, Arc4Codec, AssetId, Bytes, OnCompletion, TxnType, itxn, selector,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
#[allow(non_snake_case)]
fn DELETE_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaSunsetPluginAbiMarker as AkitaSunsetPluginAbi>::delete)
}
#[inline(always)]
#[allow(non_snake_case)]
fn DELETE_BOXES_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaSunsetPluginAbiMarker as AkitaSunsetPluginAbi>::delete_boxes)
}
#[inline(always)]
#[allow(non_snake_case)]
fn CLOSE_OUT_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaSunsetPluginAbiMarker as AkitaSunsetPluginAbi>::close_out)
}
#[inline(always)]
#[allow(non_snake_case)]
fn DELETE_ASSETS_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaSunsetPluginAbiMarker as AkitaSunsetPluginAbi>::delete_assets)
}

pub type AssetCloseParams = (Address, AssetId);

#[puya_sdk::contract(name = "SunsetPlugin")]
pub struct SunsetPlugin {}

#[puya_sdk::contract(name = "SunsetPlugin")]
impl SunsetPlugin {
    fn call_sunset(
        &self,
        sender: Address,
        appId: AppId,
        selector: puya_sdk::Bytes,
        args: Bytes,
        rekeyTo: Address,
        onCompletion: OnCompletion,
    ) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(appId);
        itxn::field_on_completion(onCompletion);
        itxn::field_rekey_to(rekeyTo);
        itxn::field_application_args(selector);
        itxn::field_application_args(args);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn delete(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        closeRemainderTo: Address,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.call_sunset(
            sender,
            appId,
            DELETE_SELECTOR(),
            closeRemainderTo.arc4_encode(),
            rekey_address(rekeyBack, wallet),
            OnCompletion::DeleteApplication,
        );
    }

    #[puya_sdk::method]
    pub fn deleteBoxes(&self, wallet: AppId, rekeyBack: bool, appId: AppId, boxes: Array<Bytes>) {
        let sender = get_controlled_spending_account(wallet);
        self.call_sunset(
            sender,
            appId,
            DELETE_BOXES_SELECTOR(),
            boxes.arc4_encode(),
            rekey_address(rekeyBack, wallet),
            OnCompletion::NoOp,
        );
    }

    #[puya_sdk::method]
    pub fn closeOut(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        closes: Array<AssetCloseParams>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.call_sunset(
            sender,
            appId,
            CLOSE_OUT_SELECTOR(),
            closes.arc4_encode(),
            rekey_address(rekeyBack, wallet),
            OnCompletion::NoOp,
        );
    }

    #[puya_sdk::method]
    pub fn deleteAssets(&self, wallet: AppId, rekeyBack: bool, appId: AppId, assets: Array<AssetId>) {
        let sender = get_controlled_spending_account(wallet);
        self.call_sunset(
            sender,
            appId,
            DELETE_ASSETS_SELECTOR(),
            assets.arc4_encode(),
            rekey_address(rekeyBack, wallet),
            OnCompletion::NoOp,
        );
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaSunsetPluginAbi {
    #[puya_sdk::method(name = "delete")]
    fn delete(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "deleteBoxes")]
    fn delete_boxes(&self, arg0: puya_sdk::DynamicArray<puya_sdk::Bytes>);
    #[puya_sdk::method(name = "closeOut")]
    fn close_out(&self, arg0: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>);
    #[puya_sdk::method(name = "deleteAssets")]
    fn delete_assets(&self, arg0: puya_sdk::DynamicArray<u64>);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaSunsetPluginAbiMarker;
impl AkitaSunsetPluginAbi for AkitaSunsetPluginAbiMarker {}

