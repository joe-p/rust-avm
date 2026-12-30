//! Port of Akita `NFDPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/nfd/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiPayment, InnerTxnFee};
use puya_sdk::{
    Address, AppId, BoxMap, Bytes, DynamicArray, GlobalState, String, global, intrinsics,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "NFDPlugin",
)]
pub struct NFDPlugin {
    #[state(key = "nfd_registry")]
    registry: GlobalState<AppId>,
    #[state(key_prefix = "r", name = "autoRenewals")]
    auto_renewals: BoxMap<AutoRenewalKey, AutoRenewal>,
}

#[puya_sdk::contract(name = "NFDPlugin")]
impl NFDPlugin {
    fn is_nfd(&self, nfd_app: AppId) -> bool {
        let (nfd_name_bytes, _) =
            intrinsics::app_global_get_ex_bytes(nfd_app.0, Bytes::from_slice(KEY_NFD_NAME));
        let nfd_name = String::from_bytes_unchecked(nfd_name_bytes);
        __puya_client_NfdRegistry::is_valid_nfd_app_id(
            self.registry.get(),
            nfd_name,
            nfd_app.0,
        )
        .submit_ret()
    }

    fn hand_back(&self, sender: Address, rekeyBack: bool, wallet: AppId) {
        if rekeyBack {
            AbiPayment::new(sender, 0)
                .sender(sender)
                .rekey_to(wallet.address())
                .submit();
        }
    }

    fn assert_owned_by(&self, app_id: AppId, sender: Address) {
        let (owner_bytes, owner_exists) =
            intrinsics::app_global_get_ex_bytes(app_id.0, Bytes::from_slice(KEY_NFD_OWNER));
        puya_sdk::logged_assert!(owner_exists && owner_bytes.len() == 32, "errNnow");
        puya_sdk::logged_assert!(
            Address::from_bytes_unchecked(owner_bytes) == sender,
            "errNnow"
        );
    }

    fn running_grant(&self, wallet: AppId) -> PluginKey {
        let (value, exists) =
            intrinsics::app_global_get_ex_bytes(wallet.0, Bytes::from_slice(KEY_CURRENT_PLUGIN));
        puya_sdk::logged_assert!(exists, "errGctx");
        let key: PluginKey = arc4::decode(value);
        puya_sdk::logged_assert!(key.plugin == global::current_application_id().0, "errGctx");
        key
    }

    fn require_scoped_grant(&self, wallet: AppId) {
        let key = self.running_grant(wallet);
        if key.caller != Address::zero() {
            return;
        }
        let info = grant_info(wallet, key.plugin, key.caller, key.escrow);
        puya_sdk::logged_assert!(info.useExecutionKey, "errNopg");
    }

    fn standard_price_raises(&self, time: u64) -> u64 {
        if time < NFD_STANDARD_PRICE_START {
            0
        } else {
            (time - NFD_STANDARD_PRICE_START) / NFD_STANDARD_PRICE_YEAR
        }
    }

    fn renewal_limit(&self, app_id: AppId, enrolled: AutoRenewal) -> u64 {
        let mut cents = enrolled.maxPriceUsd;
        let mut least = 0u64;
        let (_, has_parent) = intrinsics::app_global_get_ex_bytes(
            app_id.0,
            Bytes::from_slice(KEY_NFD_PARENT_APP_ID),
        );
        if has_parent {
            let constraints: Constraints =
                __puya_client_NfdRegistry::get_constraints(self.registry.get()).submit_ret();
            least = constraints.segmentPlatformCostInAlgo;
        } else {
            let raises = self.standard_price_raises(global::latest_timestamp())
                - self.standard_price_raises(enrolled.setAt);
            let mut i = 0u64;
            while i < raises {
                cents = cents * 102 / 100;
                i += 1;
            }
        }
        let accepted: u64 =
            __puya_client_NfdRegistry::usd_in_micro_algo(self.registry.get(), cents).submit_ret();
        if accepted > least { accepted } else { least }
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, registry: u64) {
        self.registry.set(AppId(registry));
    }

    #[puya_sdk::method]
    pub fn mint(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        nfdName: String,
        amount: u64,
        reservedFor: Address,
        linkOnMint: bool,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        let app_id = self.registry.get();
        let app_addr = app_id.address();

        let minted = __puya_client_NfdRegistry::mint_nfd(
            app_id,
            AbiPayment::new(app_addr, amount).sender(sender),
            nfdName,
            reservedFor,
            linkOnMint,
        )
        .sender(sender)
        .fee(InnerTxnFee::Pooled)
        .submit_ret();
        self.hand_back(sender, rekeyBack, wallet);
        minted
    }

    #[puya_sdk::method(name = "deleteFields")]
    pub fn delete_fields(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        fieldNames: DynamicArray<Bytes>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::delete_fields(appId, fieldNames)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "updateFields")]
    pub fn update_fields(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        fieldAndVals: DynamicArray<Bytes>,
        mbrCost: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        if mbrCost > 0 {
            AbiPayment::new(appId.address(), mbrCost)
                .sender(sender)
                .submit();
        }
        __puya_client_NfdInstance::update_fields(appId, fieldAndVals)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "linkNfdAddress")]
    pub fn link_nfd_address(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        nfdName: String,
        nfdMbrCost: u64,
        registryMbrCost: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");

        if nfdMbrCost > NFD_PLUGIN_MAX_FOREIGN_LINK_MBR {
            self.assert_owned_by(appId, sender);
        }
        let max_registry_mbr: u64 = __puya_client_NfdRegistry::cost_to_add_to_address(
            self.registry.get(),
            sender,
        )
        .submit_ret();
        puya_sdk::logged_assert!(registryMbrCost <= max_registry_mbr, "errNpmx");

        if nfdMbrCost > 0 {
            AbiPayment::new(appId.address(), nfdMbrCost)
                .sender(sender)
                .submit();
        }
        if registryMbrCost > 0 {
            AbiPayment::new(self.registry.get().address(), registryMbrCost)
                .sender(sender)
                .submit();
        }
        __puya_client_NfdRegistry::link_nfd_address(
            self.registry.get(),
            nfdName,
            appId.0,
            sender,
        )
        .sender(sender)
        .applications(appId)
        .submit();
        self.hand_back(sender, rekeyBack, wallet);
    }

    #[puya_sdk::method(name = "unlinkNfdAddress")]
    pub fn unlink_nfd_address(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        nfdName: String,
        address: Address,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdRegistry::unlink_nfd_address(
            self.registry.get(),
            nfdName,
            appId.0,
            address,
        )
        .sender(sender)
        .applications(appId)
        .submit();
        self.hand_back(sender, rekeyBack, wallet);
    }

    #[puya_sdk::method(name = "setAddressPrimaryNfd")]
    pub fn set_address_primary_nfd(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        nfdName: String,
        address: Address,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdRegistry::set_address_primary_nfd(
            self.registry.get(),
            nfdName,
            appId.0,
            address,
        )
        .sender(sender)
        .applications(appId)
        .submit();
        self.hand_back(sender, rekeyBack, wallet);
    }

    #[puya_sdk::method(name = "offerForSale")]
    pub fn offer_for_sale(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        sellAmount: u64,
        reservedFor: Address,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::offer_for_sale(appId, sellAmount, reservedFor)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "cancelSale")]
    pub fn cancel_sale(&self, wallet: AppId, rekeyBack: bool, appId: AppId) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::cancel_sale(appId)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "postOffer")]
    pub fn post_offer(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        offer: u64,
        note: String,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::post_offer(appId, offer, note)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method]
    pub fn purchase(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        maxPrice: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        let (sale_bytes, exists) =
            intrinsics::app_global_get_ex_bytes(appId.0, Bytes::from_slice(KEY_NFD_SALE_AMOUNT));
        puya_sdk::logged_assert!(exists, "errNsla");
        let sale_amount = sale_bytes.as_u64();
        puya_sdk::logged_assert!(sale_amount <= maxPrice, "errNpmx");

        __puya_client_NfdInstance::purchase(
            appId,
            AbiPayment::new(appId.address(), sale_amount).sender(sender),
        )
        .sender(sender)
        .rekey_to(rekey_address(rekeyBack, wallet))
        .submit();
    }

    #[puya_sdk::method(name = "updateHash")]
    pub fn update_hash(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        hash: Bytes,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::update_hash(appId, hash)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "contractLock")]
    pub fn contract_lock(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        lock: bool,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::contract_lock(appId, lock)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "segmentLock")]
    pub fn segment_lock(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        lock: bool,
        usdPrice: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::segment_lock(appId, lock, usdPrice)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "vaultOptInLock")]
    pub fn vault_opt_in_lock(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        lock: bool,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::vault_opt_in_lock(appId, lock)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "vaultOptIn")]
    pub fn vault_opt_in(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        assets: DynamicArray<u64>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::vault_opt_in(appId, assets)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }

    #[puya_sdk::method(name = "vaultSend")]
    pub fn vault_send(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        amount: u64,
        receiver: Address,
        note: String,
        asset: u64,
        otherAssets: DynamicArray<u64>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::vault_send(
            appId,
            amount,
            receiver,
            note,
            asset,
            otherAssets,
        )
        .sender(sender)
        .rekey_to(rekey_address(rekeyBack, wallet))
        .submit();
    }

    #[puya_sdk::method]
    pub fn renew(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        years: u64,
        maxPrice: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        let price: u64 =
            __puya_client_NfdInstance::get_renew_price(appId).sender(sender).submit_ret();
        let total = price * years;
        puya_sdk::logged_assert!(total <= maxPrice, "errNpmx");
        __puya_client_NfdInstance::renew(
            appId,
            AbiPayment::new(appId.address(), total).sender(sender),
        )
        .sender(sender)
        .rekey_to(rekey_address(rekeyBack, wallet))
        .submit();
    }

    #[puya_sdk::method(name = "enableAutoRenewUsd")]
    pub fn enable_auto_renew_usd(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        maxPriceUsd: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.assert_owned_by(appId, sender);
        let constraints: Constraints =
            __puya_client_NfdRegistry::get_constraints(self.registry.get()).submit_ret();
        puya_sdk::logged_assert!(
            maxPriceUsd >= constraints.segmentPlatformCostInUsd,
            "errNplo"
        );

        let key = AutoRenewalKey {
            wallet: wallet.0,
            nfd: appId.0,
        };
        if !self.auto_renewals.exists(key) {
            AbiPayment::new(global::current_application_address(), NFD_PLUGIN_AUTO_RENEW_MBR)
                .sender(sender)
                .rekey_to(rekey_address(rekeyBack, wallet))
                .submit();
        } else {
            self.hand_back(sender, rekeyBack, wallet);
        }
        self.auto_renewals.set(
            key,
            AutoRenewal {
                maxPriceUsd,
                setAt: global::latest_timestamp(),
                account: sender,
            },
        );
    }

    #[puya_sdk::method(name = "disableAutoRenew")]
    pub fn disable_auto_renew(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let key = AutoRenewalKey {
            wallet: wallet.0,
            nfd: appId,
        };
        puya_sdk::logged_assert!(self.auto_renewals.exists(key), "errNenr");
        let enrolled = self.auto_renewals.get(key);
        let payer = enrolled.account;
        self.auto_renewals.delete(key);
        AbiPayment::new(payer, NFD_PLUGIN_AUTO_RENEW_MBR).submit();
        self.hand_back(sender, rekeyBack, wallet);
    }

    #[puya_sdk::method(name = "autoRenew")]
    pub fn auto_renew(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        maxPrice: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        let key = AutoRenewalKey {
            wallet: wallet.0,
            nfd: appId.0,
        };
        puya_sdk::logged_assert!(self.auto_renewals.exists(key), "errNenr");
        let enrolled = self.auto_renewals.get(key);
        puya_sdk::logged_assert!(enrolled.account == sender, "errNenr");
        self.assert_owned_by(appId, sender);

        let (expiration_bytes, expiration_exists) = intrinsics::app_global_get_ex_bytes(
            appId.0,
            Bytes::from_slice(KEY_NFD_EXPIRATION),
        );
        puya_sdk::logged_assert!(expiration_exists, "errNarn");
        let expiration = expiration_bytes.as_u64();
        puya_sdk::logged_assert!(expiration > 0, "errNarn");
        let now = global::latest_timestamp();
        puya_sdk::logged_assert!(expiration >= now, "errNarn");
        puya_sdk::logged_assert!(
            expiration <= now + NFD_PLUGIN_AUTO_RENEW_WINDOW,
            "errNarn"
        );

        let price: u64 =
            __puya_client_NfdInstance::get_renew_price(appId).sender(sender).submit_ret();
        puya_sdk::logged_assert!(
            price <= maxPrice && price <= self.renewal_limit(appId, enrolled),
            "errNpmx"
        );
        __puya_client_NfdInstance::renew(
            appId,
            AbiPayment::new(appId.address(), price).sender(sender),
        )
        .sender(sender)
        .rekey_to(rekey_address(rekeyBack, wallet))
        .submit();
    }

    #[puya_sdk::method(name = "setPrimaryAddress")]
    pub fn set_primary_address(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        fieldName: String,
        address: Address,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        puya_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        __puya_client_NfdInstance::set_primary_address(appId, fieldName, address)
            .sender(sender)
            .rekey_to(rekey_address(rekeyBack, wallet))
            .submit();
    }
}
