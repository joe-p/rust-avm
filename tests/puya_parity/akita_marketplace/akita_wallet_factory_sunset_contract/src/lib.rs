#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{
    Address, AppId, Arc4Codec, Array, Box, Bytes, GlobalState, OnCompletion, String, TxnType,
    global, itxn,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

fn update_wallet_inner(
    wallet: u64,
    version: String,
    grow_to: u64,
    num_uint: u64,
    num_bytes: u64,
) {
    let key_bc = Bytes::from_slice(GLOBAL_KEY_BOXED_CONTRACT);
    let clear_program = Bytes::from_slice(SUNSET_CLEAR_PROGRAM);
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(wallet));
    itxn::field_application_args(Bytes::from_slice(SEL_ABSTRACTED_ACCOUNT_UPDATE));
    itxn::field_application_args(version.arc4_encode());
    itxn::field_on_completion(OnCompletion::UpdateApplication);
    if grow_to > 0 {
        itxn::field_extra_program_pages(grow_to);
        itxn::field_global_num_uint(num_uint);
        itxn::field_global_num_byte_slice(num_bytes);
    }
    itxn::field_clear_state_program_pages(clear_program);
    itxn::field_approval_program_pages(boxed_program_chunk(key_bc, 0));
    itxn::field_approval_program_pages(boxed_program_chunk(key_bc, 1));
    itxn::field_approval_program_pages(boxed_program_chunk(key_bc, 2));
    itxn::field_approval_program_pages(boxed_program_chunk(key_bc, 3));
    itxn::field_fee(0);
    itxn::submit();
}

fn call_wallet_one_arg(wallet: u64, selector: &[u8; 4], arg: Bytes, on_completion: Option<OnCompletion>) {
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_sender(global::current_application_address());
    itxn::field_application_id(AppId(wallet));
    itxn::field_application_args(Bytes::from_slice(selector));
    itxn::field_application_args(arg);
    if let Some(oc) = on_completion {
        itxn::field_on_completion(oc);
    }
    itxn::field_fee(0);
    itxn::submit();
}

#[puya_sdk::contract(
    name = "WalletFactorySunsetContract",
    avm_version = "13",
    autosalt = "false"
)]
pub struct WalletFactorySunsetContract {
    #[state(name = "childContractVersion")]
    child_contract_version: GlobalState<String>,
    #[state(key = "bc", name = "boxedContract")]
    boxed_contract: Box<Bytes>,
}

#[puya_sdk::contract(name = "WalletFactorySunsetContract")]
impl WalletFactorySunsetContract {
    fn auth(&self) {
        sunset_auth();
    }

    #[puya_sdk::method(name = "updateWallet")]
    pub fn update_wallet(&self, wallet: u64) {
        self.auth();
        let key_bc = Bytes::from_slice(GLOBAL_KEY_BOXED_CONTRACT);
        let clear_program = Bytes::from_slice(SUNSET_CLEAR_PROGRAM);
        let size = boxed_program_size(key_bc);
        let needed = program_extra_pages(size, clear_program.len() as u64, 0);
        let (current, _) = puya_sdk::intrinsics::app_params_extra_program_pages(AppId(wallet));
        let grow_to = if needed > current { needed } else { 0 };
        let version = self.child_contract_version.value();
        if grow_to > 0 {
            let num_uint = AppId(wallet).global_num_uint();
            let num_bytes = AppId(wallet).global_num_byte_slice();
            update_wallet_inner(wallet, version, grow_to, num_uint, num_bytes);
        } else {
            update_wallet_inner(wallet, version, 0, 0, 0);
        }
    }

    #[puya_sdk::method(name = "deleteWalletBoxes")]
    pub fn delete_wallet_boxes(&self, wallet: u64, boxes: Array<Bytes>) {
        self.auth();
        call_wallet_one_arg(
            wallet,
            SEL_SUNSET_DELETE_BOXES,
            boxes.arc4_encode(),
            None,
        );
    }

    #[puya_sdk::method(name = "closeOutWallet")]
    pub fn close_out_wallet(&self, wallet: u64, closes: Array<(Address, u64)>) {
        self.auth();
        call_wallet_one_arg(
            wallet,
            SEL_SUNSET_CLOSE_OUT,
            closes.arc4_encode(),
            None,
        );
    }

    #[puya_sdk::method(name = "deleteWalletAssets")]
    pub fn delete_wallet_assets(&self, wallet: u64, assets: Array<u64>) {
        self.auth();
        call_wallet_one_arg(
            wallet,
            SEL_SUNSET_DELETE_ASSETS,
            assets.arc4_encode(),
            None,
        );
    }

    #[puya_sdk::method(name = "deleteWalletEscrows")]
    pub fn delete_wallet_escrows(
        &self,
        wallet: u64,
        escrowFactory: u64,
        escrowIds: Array<u64>,
    ) {
        self.auth();
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(global::current_application_address());
        itxn::field_application_id(AppId(wallet));
        itxn::field_application_args(Bytes::from_slice(SEL_SUNSET_DELETE_ESCROWS));
        itxn::field_application_args(Bytes::from_u64(escrowFactory));
        itxn::field_application_args(escrowIds.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method(name = "deleteWallet")]
    pub fn delete_wallet(&self, wallet: u64, closeRemainderTo: Address) {
        self.auth();
        call_wallet_one_arg(
            wallet,
            SEL_SUNSET_DELETE,
            closeRemainderTo.as_bytes(),
            Some(OnCompletion::DeleteApplication),
        );
    }

    #[puya_sdk::method(name = "deleteBoxedContract")]
    pub fn delete_boxed_contract(&self) {
        self.auth();
        self.boxed_contract.delete();
    }

    #[puya_sdk::method(name = "deleteBoxes")]
    pub fn delete_boxes(&self, boxes: Array<Bytes>) {
        self.auth();
        box_delete_all(boxes);
    }

    #[puya_sdk::method(name = "closeOut")]
    pub fn close_out(&self, closes: Array<(Address, u64)>) {
        self.auth();
        itxn_asset_close_outs(closes);
    }

    #[puya_sdk::method(name = "deleteAssets")]
    pub fn delete_assets(&self, assets: Array<u64>) {
        self.auth();
        itxn_delete_assets(assets);
    }

    #[puya_sdk::method(name = "delete", allow_actions = ["DeleteApplication"])]
    pub fn delete(&self, closeRemainderTo: Address) {
        self.auth();
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(closeRemainderTo);
        itxn::field_fee(0);
        itxn::submit();
    }
}

