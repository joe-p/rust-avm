//! Port of Akita's `MarketplacePlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/marketplace/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::Arc4Codec;
use avm_sdk::{
    Address, AppId, Array, AssetId, Bytes, FixedBytes, GlobalState, String, global, intrinsics, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "MarketplacePlugin",
    state_totals(global_bytes = 1, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
pub struct MarketplacePlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
    #[state(key = "factory")]
    factory: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "MarketplacePlugin")]
impl MarketplacePlugin {
    #[avm_sdk::method(create = "require")]
    pub fn createApplication(&self, version: String, factory: u64, akitaDAO: u64) {
        self.version.set(version);
        self.factory.set(AppId(factory));
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    pub fn list(
        &self,
        wallet: u64,
        rekeyBack: bool,
        asset: u64,
        assetAmount: u64,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        reservedFor: Address,
        gateID: u64,
        marketplace: Address,
        name: String,
        proof: Array<FixedBytes<32>>,
        maxCreatorRoyalty: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(AppId(wallet));

        let balance = intrinsics::asset_holding_balance(sender, AssetId(asset)).0;
        avm_sdk::logged_assert!(balance >= assetAmount, "errNena");

        let factory = self.factory.value();
        let factoryAddress = factory.address();

        if !factoryAddress.is_opted_in_asset(AssetId(asset)) {
            emit_payment(
                true,
                sender,
                factoryAddress,
                global::asset_opt_in_min_balance(),
            );
            emit_app_call(
                false,
                true,
                sender,
                factory,
                false,
                Address::zero(),
                SEL_MARKETPLACE_OPT_IN_PRIZE,
                (asset,),
            );
            submit_inner();
        }

        if paymentAsset != 0 && !factoryAddress.is_opted_in_asset(AssetId(paymentAsset)) {
            let optinMBR: u64 = app_call_ret::<_, u64>(
                true,
                sender,
                factory,
                false,
                Address::zero(),
                SEL_MARKETPLACE_OPT_IN_COST,
                (paymentAsset,),
            );
            emit_payment(true, sender, factoryAddress, optinMBR);
            emit_app_call(
                false,
                true,
                sender,
                factory,
                false,
                Address::zero(),
                SEL_MARKETPLACE_OPT_IN,
                (paymentAsset,),
            );
            submit_inner();
        }

        let childContractMBR: u64 = app_call_ret::<_, u64>(
            true,
            sender,
            factory,
            false,
            Address::zero(),
            SEL_MARKETPLACE_LIST_COST,
            (asset, paymentAsset, false),
        );

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        emit_payment(true, sender, factoryAddress, childContractMBR);
        emit_asset_transfer(false, sender, factoryAddress, asset, assetAmount);
        emit_app_call(
            false,
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_MARKETPLACE_LIST,
            (
                price,
                paymentAsset,
                expiration,
                reservedFor,
                gateID,
                marketplace,
                name,
                proof,
                wallet,
                maxCreatorRoyalty,
            ),
        );
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn listPrizeBox(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeBox: u64,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        reservedFor: Address,
        gateID: u64,
        marketplace: Address,
    ) -> u64 {
        let sender = get_controlled_spending_account(AppId(wallet));

        avm_sdk::logged_assert!(
            get_prize_box_owner(self.akitaDAO.value(), AppId(prizeBox)) == sender,
            "errNpbo"
        );

        let factory = self.factory.value();
        let factoryAddress = factory.address();

        if paymentAsset != 0 && !factoryAddress.is_opted_in_asset(AssetId(paymentAsset)) {
            let optinMBR: u64 = app_call_ret::<_, u64>(
                true,
                sender,
                factory,
                false,
                Address::zero(),
                SEL_MARKETPLACE_OPT_IN_COST,
                (paymentAsset,),
            );
            emit_payment(true, sender, factoryAddress, optinMBR);
            emit_app_call(
                false,
                true,
                sender,
                factory,
                false,
                Address::zero(),
                SEL_MARKETPLACE_OPT_IN,
                (paymentAsset,),
            );
            submit_inner();
        }

        let childContractMBR: u64 = app_call_ret::<_, u64>(
            true,
            sender,
            factory,
            false,
            Address::zero(),
            SEL_MARKETPLACE_LIST_COST,
            (0u64, paymentAsset, true),
        );

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        emit_prize_box_transfer(true, sender, prizeBox, factoryAddress);
        emit_payment(false, sender, factoryAddress, childContractMBR);
        emit_app_call(
            false,
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_MARKETPLACE_LIST_PRIZE_BOX,
            (
                price,
                paymentAsset,
                expiration,
                reservedFor,
                gateID,
                marketplace,
                wallet,
            ),
        );
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn purchase(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        marketplace: Address,
        maxPrice: u64,
        args: Array<Bytes>,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));

        let factory = self.factory.value();
        avm_sdk::logged_assert!(
            AppId(appId).creator() == factory.address(),
            "errLcnm"
        );

        let price = app_global_u64_ignoring_existence(AppId(appId), KEY_LISTING_PRICE);
        avm_sdk::logged_assert!(price <= maxPrice, "errPamx");
        let paymentAsset =
            app_global_u64_ignoring_existence(AppId(appId), KEY_LISTING_PAYMENT_ASSET);
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let factoryAddress = factory.address();

        if paymentAsset == 0 {
            if args.len() > 0 {
                let gate = akita_app_gate(self.akitaDAO.value());
                let gateID =
                    app_global_u64_ignoring_existence(AppId(appId), KEY_LISTING_GATE_ID);
                let ctx = gate_ctx_bytes(self.akitaDAO.value(), AppId(wallet));
                emit_payment(true, sender, factoryAddress, price);
                emit_gate_call(
                    false,
                    false,
                    Address::zero(),
                    gate,
                    SEL_GATE_MUST_CHECK_FOR,
                    ctx,
                    gateID,
                    args.arc4_encode(),
                );
                emit_app_call(
                    false,
                    true,
                    sender,
                    factory,
                    true,
                    rekeyTo,
                    SEL_MARKETPLACE_GATED_PURCHASE,
                    (appId, marketplace, wallet),
                );
                submit_inner();
            } else {
                emit_payment(true, sender, factoryAddress, price);
                emit_app_call(
                    false,
                    true,
                    sender,
                    factory,
                    true,
                    rekeyTo,
                    SEL_MARKETPLACE_PURCHASE,
                    (appId, marketplace),
                );
                submit_inner();
            }
        } else if args.len() > 0 {
            let gate = akita_app_gate(self.akitaDAO.value());
            let gateID = app_global_u64_ignoring_existence(AppId(appId), KEY_LISTING_GATE_ID);
            let ctx = gate_ctx_bytes(self.akitaDAO.value(), AppId(wallet));
            emit_asset_transfer(true, sender, factoryAddress, paymentAsset, price);
            emit_gate_call(
                false,
                false,
                Address::zero(),
                gate,
                SEL_GATE_MUST_CHECK_FOR,
                ctx,
                gateID,
                args.arc4_encode(),
            );
            emit_app_call(
                false,
                true,
                sender,
                factory,
                true,
                rekeyTo,
                SEL_MARKETPLACE_GATED_PURCHASE_ASA,
                (appId, marketplace, wallet),
            );
            submit_inner();
        } else {
            emit_asset_transfer(true, sender, factoryAddress, paymentAsset, price);
            emit_app_call(
                false,
                true,
                sender,
                factory,
                true,
                rekeyTo,
                SEL_MARKETPLACE_PURCHASE_ASA,
                (appId, marketplace),
            );
            submit_inner();
        }
    }

    #[avm_sdk::method]
    pub fn changePrice(&self, wallet: u64, rekeyBack: bool, appId: u64, price: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));

        let factory = self.factory.value();
        avm_sdk::logged_assert!(
            AppId(appId).creator() == factory.address(),
            "errLcnm"
        );
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_LISTING_CHANGE_PRICE,
            (price,),
        );
    }

    #[avm_sdk::method]
    pub fn delist(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));

        let factory = self.factory.value();
        avm_sdk::logged_assert!(
            AppId(appId).creator() == factory.address(),
            "errLcnm"
        );
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_MARKETPLACE_DELIST,
            (appId,),
        );
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.value()).address(),
            "errNdao"
        );
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
