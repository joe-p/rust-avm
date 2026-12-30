//! Port of Akita's `WelcomePlugin` (`arc58/plugins/welcome/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::{
    Address, AppId, Array, Arc4Codec, AssetId, Bytes, FixedBytes, GlobalState, String, TxnType,
    global, intrinsics, itxn, selector,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const FACTORY_COST: &[u8; 4] = selector!("cost()uint64");
const FACTORY_NEW_ACCOUNT: &[u8; 4] = selector!(
    "newAccount(pay,address,address,string,address,byte[32],string,bool,uint64,uint64[],(uint64,address,string,bool,uint8,uint64,uint64,(byte[4],uint64)[],bool,bool,bool,bool,bool)[])uint64"
);

#[avm_sdk::contract(name = "WelcomePlugin")]
pub struct WelcomePlugin {
    #[state(key = "factory")]
    factory: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "WelcomePlugin")]
impl WelcomePlugin {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, factory: AppId) {
        avm_sdk::logged_assert!(factory.0 != 0, "welcomeInvalidFactory");
        self.factory.set(factory);
    }

    #[avm_sdk::method]
    pub fn sponsor(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        admin: Address,
        nickname: String,
        salt: FixedBytes<32>,
        useMainWalletReferrer: bool,
        maxCost: u64,
    ) -> u64 {
        self.new_wallet(
            wallet,
            rekeyBack,
            admin,
            nickname,
            salt,
            useMainWalletReferrer,
            0,
            0,
            maxCost,
        )
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn sendToAnyone(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        admin: Address,
        nickname: String,
        salt: FixedBytes<32>,
        useMainWalletReferrer: bool,
        asset: u64,
        amount: u64,
        maxCost: u64,
    ) -> u64 {
        avm_sdk::logged_assert!(amount > 0, "welcomeEmptyGift");
        self.new_wallet(
            wallet,
            rekeyBack,
            admin,
            nickname,
            salt,
            useMainWalletReferrer,
            asset,
            amount,
            maxCost,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn new_wallet(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        admin: Address,
        nickname: String,
        salt: FixedBytes<32>,
        useMainWalletReferrer: bool,
        asset: u64,
        amount: u64,
        maxCost: u64,
    ) -> u64 {
        avm_sdk::logged_assert!(admin != Address::zero(), "welcomeInvalidAdmin");
        let sender = get_spending_account(wallet);
        avm_sdk::logged_assert!(sender != Address::zero(), "welcomeInactiveWallet");
        avm_sdk::logged_assert!(
            sender.auth_address() == global::current_application_address(),
            "welcomeMissingAuthority"
        );

        let factory = self.factory.value();
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(factory);
        itxn::field_application_args(Bytes::from_slice(FACTORY_COST));
        itxn::field_fee(0);
        itxn::submit();
        let cost = arc4::abi_return::<u64>();
        let total = cost
            + if asset == 0 {
                amount
            } else {
                global::asset_opt_in_min_balance()
            };
        avm_sdk::logged_assert!(total <= maxCost, "welcomeCostLimitExceeded");

        let mut assets = Array::<u64>::new();
        if asset != 0 {
            assets.push(asset);
        }
        let referrer = if useMainWalletReferrer {
            plugin_principal(wallet, factory.0)
        } else {
            sender
        };

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(sender);
        itxn::field_receiver(factory.address());
        itxn::field_amount(total);
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(factory);
        itxn::field_rekey_to(if asset == 0 {
            rekey_address(rekeyBack, wallet)
        } else {
            Address::zero()
        });
        itxn::field_application_args(Bytes::from_slice(FACTORY_NEW_ACCOUNT));
        itxn::field_application_args(Address::zero().arc4_encode());
        itxn::field_application_args(admin.arc4_encode());
        itxn::field_application_args(nickname.arc4_encode());
        itxn::field_application_args(referrer.arc4_encode());
        itxn::field_application_args(salt.arc4_encode());
        itxn::field_application_args(String::empty().arc4_encode());
        itxn::field_application_args(true.arc4_encode());
        itxn::field_application_args((if asset == 0 { amount } else { 0 }).arc4_encode());
        itxn::field_application_args(assets.arc4_encode());
        itxn::field_application_args(Bytes::from_slice(&[0, 0]));
        itxn::field_fee(0);
        itxn::submit();
        let id = arc4::abi_return::<u64>();

        if asset != 0 {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_sender(sender);
            itxn::field_asset_receiver(AppId(id).address());
            itxn::field_xfer_asset(AssetId(asset));
            itxn::field_asset_amount(amount);
            itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
            itxn::field_fee(0);
            itxn::submit();
        }
        id
    }
}
