//! Port of Akita's `AsaManagerPlugin` (`arc58/plugins/asa-manager/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::gtxn::{PaymentTransaction, TransactionBase};
use puya_sdk::{Address, AppId, Array, AssetId, Bytes, String, TxnType, assert, global, itxn, tx};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

pub type CreateAssetParams = (
    String,
    String,
    u64,
    u64,
    Address,
    Address,
    Address,
    Address,
    bool,
    String,
);

#[puya_sdk::contract(name = "AsaManagerPlugin")]
pub struct AsaManagerPlugin {}

#[puya_sdk::contract(name = "AsaManagerPlugin")]
impl AsaManagerPlugin {
    #[puya_sdk::method]
    pub fn opUp(&self) {}

    #[puya_sdk::method]
    pub fn mint(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        assets: Array<CreateAssetParams>,
        mbrPayment: PaymentTransaction,
    ) -> Array<u64> {
        let sender = get_controlled_spending_account(wallet);

        puya_sdk::logged_assert!(mbrPayment.receiver() == sender, "errIpay");
        puya_sdk::logged_assert!(
            mbrPayment.amount() == global::asset_create_min_balance() * assets.len(),
            "errIpay"
        );

        let mut assetsCreated = Array::<u64>::new();
        let mut i: u64 = 0;
        while i < assets.len() {
            let (
                assetName,
                unitName,
                total,
                decimals,
                manager,
                reserve,
                freeze,
                clawback,
                defaultFrozen,
                url,
            ) = assets.get(i);

            itxn::begin();
            itxn::field_type_enum(TxnType::AssetConfig);
            itxn::field_sender(sender);
            itxn::field_config_asset_name(assetName.as_bytes());
            itxn::field_config_asset_unit_name(unitName.as_bytes());
            itxn::field_config_asset_total(total);
            itxn::field_config_asset_decimals(decimals);
            itxn::field_config_asset_manager(manager);
            itxn::field_config_asset_reserve(reserve);
            itxn::field_config_asset_freeze(freeze);
            itxn::field_config_asset_clawback(clawback);
            itxn::field_config_asset_default_frozen(defaultFrozen);
            itxn::field_config_asset_url(url.as_bytes());
            itxn::field_rekey_to(if i < assets.len() - 1 {
                Address::zero()
            } else {
                rekey_address(rekeyBack, wallet)
            });
            itxn::field_fee(0);
            itxn::submit();

            assetsCreated.push(itxn::created_asset_id().0);
            i += 1;
        }
        assetsCreated
    }

    #[puya_sdk::method]
    pub fn delete(&self, wallet: AppId, rekeyBack: bool, assets: Array<u64>) {
        let sender = get_controlled_spending_account(wallet);
        let mut i: u64 = 0;
        while i < assets.len() {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetConfig);
            itxn::field_sender(sender);
            itxn::field_config_asset(AssetId(assets.get(i)));
            itxn::field_rekey_to(if i < assets.len() - 1 {
                Address::zero()
            } else {
                rekey_address(rekeyBack, wallet)
            });
            itxn::field_fee(0);
            itxn::submit();
            i += 1;
        }
    }
}
