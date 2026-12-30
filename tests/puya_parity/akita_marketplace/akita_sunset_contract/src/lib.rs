#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{Address, Array, Bytes, String, itxn};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(name = "SunsetContract", avm_version = "13", autosalt = "false")]
pub struct SunsetContract;

#[puya_sdk::contract(name = "SunsetContract")]
impl SunsetContract {
    #[puya_sdk::method(name = "delete", allow_actions = ["DeleteApplication"])]
    pub fn delete(&self, closeRemainderTo: Address) {
        sunset_auth();
        itxn::begin();
        itxn::field_type_enum(puya_sdk::TxnType::Payment);
        itxn::field_close_remainder_to(closeRemainderTo);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method(name = "deleteBoxes")]
    pub fn delete_boxes(&self, boxes: Array<Bytes>) {
        sunset_auth();
        box_delete_all(boxes);
    }

    #[puya_sdk::method(name = "closeOut")]
    pub fn close_out(&self, closes: Array<(Address, u64)>) {
        sunset_auth();
        itxn_asset_close_outs(closes);
    }

    #[puya_sdk::method(name = "deleteAssets")]
    pub fn delete_assets(&self, assets: Array<u64>) {
        sunset_auth();
        itxn_delete_assets(assets);
    }

    #[puya_sdk::method(name = "deleteEscrows")]
    pub fn delete_escrows(&self, escrowFactory: u64, escrowIds: Array<u64>) {
        sunset_auth();
        itxn_delete_escrows(escrowFactory, escrowIds);
    }

    #[puya_sdk::method(name = "reclaimWalletEscrows")]
    pub fn reclaim_wallet_escrows(
        &self,
        wallet: u64,
        reclaims: Array<(String, u64, u64, bool)>,
    ) {
        sunset_auth();
        itxn_reclaim_wallet_escrows(wallet, reclaims);
    }
}

