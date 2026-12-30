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

const DELETE_SELECTOR: &[u8; 4] = selector!("delete(address)void");
const DELETE_BOXES_SELECTOR: &[u8; 4] = selector!("deleteBoxes(byte[][])void");
const CLOSE_OUT_SELECTOR: &[u8; 4] = selector!("closeOut((address,uint64)[])void");
const DELETE_ASSETS_SELECTOR: &[u8; 4] = selector!("deleteAssets(uint64[])void");

pub type AssetCloseParams = (Address, AssetId);

#[puya_sdk::contract(name = "SunsetPlugin")]
pub struct SunsetPlugin {}

#[puya_sdk::contract(name = "SunsetPlugin")]
impl SunsetPlugin {
    fn call_sunset(
        &self,
        sender: Address,
        appId: AppId,
        selector: &[u8; 4],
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
        itxn::field_application_args(Bytes::from_slice(selector));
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
            DELETE_SELECTOR,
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
            DELETE_BOXES_SELECTOR,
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
            CLOSE_OUT_SELECTOR,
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
            DELETE_ASSETS_SELECTOR,
            assets.arc4_encode(),
            rekey_address(rekeyBack, wallet),
            OnCompletion::NoOp,
        );
    }
}
