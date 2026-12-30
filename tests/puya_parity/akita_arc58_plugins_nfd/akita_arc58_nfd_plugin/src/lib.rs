//! Port of Akita `NFDPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/nfd/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::{
    Address, AppId, BoxMap, Bytes, DynamicArray, GlobalState, String, global, intrinsics,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "NFDPlugin",
    state_totals(global_bytes = 0, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct NFDPlugin {
    #[state(key = "nfd_registry")]
    registry: GlobalState<AppId>,
    #[state(key_prefix = "r")]
    autoRenewals: BoxMap<AutoRenewalKey, AutoRenewal>,
}

#[avm_sdk::contract(name = "NFDPlugin")]
impl NFDPlugin {
    fn is_nfd(&self, nfd_app: AppId) -> bool {
        let (nfd_name_bytes, _) =
            intrinsics::app_global_get_ex_bytes(nfd_app.0, Bytes::from_slice(KEY_NFD_NAME));
        let nfd_name = String::from_bytes_unchecked(nfd_name_bytes);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_NFD_IS_VALID_APP_ID,
            false,
            Address::zero(),
            false,
            Address::zero(),
            0,
        );
        push_arg(nfd_name);
        push_arg(nfd_app.0);
        submit_inner();
        abi_return::<bool>()
    }

    fn hand_back(&self, sender: Address, rekeyBack: bool, wallet: AppId) {
        if rekeyBack {
            submit_standalone_payment(sender, sender, 0, wallet.address());
        }
    }

    fn assert_owned_by(&self, app_id: AppId, sender: Address) {
        let (owner_bytes, owner_exists) =
            intrinsics::app_global_get_ex_bytes(app_id.0, Bytes::from_slice(KEY_NFD_OWNER));
        avm_sdk::logged_assert!(owner_exists && owner_bytes.len() == 32, "errNnow");
        avm_sdk::logged_assert!(
            Address::from_bytes_unchecked(owner_bytes) == sender,
            "errNnow"
        );
    }

    fn running_grant(&self, wallet: AppId) -> PluginKey {
        let (value, exists) =
            intrinsics::app_global_get_ex_bytes(wallet.0, Bytes::from_slice(KEY_CURRENT_PLUGIN));
        avm_sdk::logged_assert!(exists, "errGctx");
        let key: PluginKey = arc4::decode(value);
        avm_sdk::logged_assert!(key.plugin == global::current_application_id().0, "errGctx");
        key
    }

    fn require_scoped_grant(&self, wallet: AppId) {
        let key = self.running_grant(wallet);
        if key.caller != Address::zero() {
            return;
        }
        let info = grant_info(wallet, key.plugin, key.caller, key.escrow);
        avm_sdk::logged_assert!(info.useExecutionKey, "errNopg");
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
            emit_app_call(
                true,
                self.registry.get(),
                SEL_NFD_REGISTRY_GET_CONSTRAINTS,
                false,
                Address::zero(),
                false,
                Address::zero(),
                0,
            );
            submit_inner();
            let constraints = abi_return::<Constraints>();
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
        emit_app_call(
            true,
            self.registry.get(),
            SEL_NFD_REGISTRY_USD_IN_MICRO_ALGO,
            false,
            Address::zero(),
            false,
            Address::zero(),
            0,
        );
        push_arg(cents);
        submit_inner();
        let accepted = abi_return::<u64>();
        if accepted > least { accepted } else { least }
    }

    fn call_nfd_with_rekey(
        &self,
        app_id: AppId,
        selector: &[u8; 4],
        sender: Address,
        rekeyBack: bool,
        wallet: AppId,
    ) {
        emit_app_call(
            true,
            app_id,
            selector,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
    }

    fn call_registry_with_app(
        &self,
        selector: &[u8; 4],
        sender: Address,
        nfd_name: String,
        app_id: AppId,
        address: Address,
    ) {
        emit_app_call(
            true,
            self.registry.get(),
            selector,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_app(app_id);
        push_arg(nfd_name);
        push_arg(app_id.0);
        push_arg(address);
        submit_inner();
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, registry: u64) {
        self.registry.set(AppId(registry));
    }

    #[avm_sdk::method]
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

        emit_payment(
            true,
            true,
            sender,
            app_addr,
            amount,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            app_id,
            SEL_NFD_REGISTRY_MINT_NFD,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(nfdName);
        push_arg(reservedFor);
        push_arg(linkOnMint);
        submit_inner();
        let minted = abi_return::<u64>();
        self.hand_back(sender, rekeyBack, wallet);
        minted
    }

    #[avm_sdk::method(name = "deleteFields")]
    pub fn delete_fields(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        fieldNames: DynamicArray<Bytes>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_DELETE_FIELDS, sender, rekeyBack, wallet);
        push_arg(fieldNames);
        submit_inner();
    }

    #[avm_sdk::method(name = "updateFields")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        if mbrCost > 0 {
            emit_payment(
                true,
                true,
                sender,
                appId.address(),
                mbrCost,
                false,
                Address::zero(),
            );
            submit_inner();
        }
        self.call_nfd_with_rekey(appId, SEL_NFD_UPDATE_FIELDS, sender, rekeyBack, wallet);
        push_arg(fieldAndVals);
        submit_inner();
    }

    #[avm_sdk::method(name = "linkNfdAddress")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");

        if nfdMbrCost > NFD_PLUGIN_MAX_FOREIGN_LINK_MBR {
            self.assert_owned_by(appId, sender);
        }
        emit_app_call(
            true,
            self.registry.get(),
            SEL_NFD_REGISTRY_COST_TO_ADD,
            false,
            Address::zero(),
            false,
            Address::zero(),
            0,
        );
        push_arg(sender);
        submit_inner();
        let max_registry_mbr = abi_return::<u64>();
        avm_sdk::logged_assert!(registryMbrCost <= max_registry_mbr, "errNpmx");

        if nfdMbrCost > 0 {
            emit_payment(
                true,
                true,
                sender,
                appId.address(),
                nfdMbrCost,
                false,
                Address::zero(),
            );
            submit_inner();
        }
        if registryMbrCost > 0 {
            emit_payment(
                true,
                true,
                sender,
                self.registry.get().address(),
                registryMbrCost,
                false,
                Address::zero(),
            );
            submit_inner();
        }
        emit_app_call(
            true,
            self.registry.get(),
            SEL_NFD_REGISTRY_LINK,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_app(appId);
        push_arg(nfdName);
        push_arg(appId.0);
        push_arg(sender);
        submit_inner();
        self.hand_back(sender, rekeyBack, wallet);
    }

    #[avm_sdk::method(name = "unlinkNfdAddress")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_registry_with_app(
            SEL_NFD_REGISTRY_UNLINK,
            sender,
            nfdName,
            appId,
            address,
        );
        self.hand_back(sender, rekeyBack, wallet);
    }

    #[avm_sdk::method(name = "setAddressPrimaryNfd")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_registry_with_app(
            SEL_NFD_REGISTRY_SET_PRIMARY,
            sender,
            nfdName,
            appId,
            address,
        );
        self.hand_back(sender, rekeyBack, wallet);
    }

    #[avm_sdk::method(name = "offerForSale")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_OFFER_FOR_SALE, sender, rekeyBack, wallet);
        push_arg(sellAmount);
        push_arg(reservedFor);
        submit_inner();
    }

    #[avm_sdk::method(name = "cancelSale")]
    pub fn cancel_sale(&self, wallet: AppId, rekeyBack: bool, appId: AppId) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_CANCEL_SALE, sender, rekeyBack, wallet);
        submit_inner();
    }

    #[avm_sdk::method(name = "postOffer")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_POST_OFFER, sender, rekeyBack, wallet);
        push_arg(offer);
        push_arg(note);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn purchase(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        maxPrice: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        let (sale_bytes, exists) =
            intrinsics::app_global_get_ex_bytes(appId.0, Bytes::from_slice(KEY_NFD_SALE_AMOUNT));
        avm_sdk::logged_assert!(exists, "errNsla");
        let sale_amount = sale_bytes.as_u64();
        avm_sdk::logged_assert!(sale_amount <= maxPrice, "errNpmx");

        emit_payment(
            true,
            true,
            sender,
            appId.address(),
            sale_amount,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            appId,
            SEL_NFD_PURCHASE,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        submit_inner();
    }

    #[avm_sdk::method(name = "updateHash")]
    pub fn update_hash(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        hash: Bytes,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_UPDATE_HASH, sender, rekeyBack, wallet);
        push_arg(hash);
        submit_inner();
    }

    #[avm_sdk::method(name = "contractLock")]
    pub fn contract_lock(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        lock: bool,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_CONTRACT_LOCK, sender, rekeyBack, wallet);
        push_arg(lock);
        submit_inner();
    }

    #[avm_sdk::method(name = "segmentLock")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_SEGMENT_LOCK, sender, rekeyBack, wallet);
        push_arg(lock);
        push_arg(usdPrice);
        submit_inner();
    }

    #[avm_sdk::method(name = "vaultOptInLock")]
    pub fn vault_opt_in_lock(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        lock: bool,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_VAULT_OPT_IN_LOCK, sender, rekeyBack, wallet);
        push_arg(lock);
        submit_inner();
    }

    #[avm_sdk::method(name = "vaultOptIn")]
    pub fn vault_opt_in(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        assets: DynamicArray<u64>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_VAULT_OPT_IN, sender, rekeyBack, wallet);
        push_arg(assets);
        submit_inner();
    }

    #[avm_sdk::method(name = "vaultSend")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(appId, SEL_NFD_VAULT_SEND, sender, rekeyBack, wallet);
        push_arg(amount);
        push_arg(receiver);
        push_arg(note);
        push_arg(asset);
        push_arg(otherAssets);
        submit_inner();
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        emit_app_call(
            true,
            appId,
            SEL_NFD_GET_RENEW_PRICE,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        submit_inner();
        let price = abi_return::<u64>();
        let total = price * years;
        avm_sdk::logged_assert!(total <= maxPrice, "errNpmx");
        emit_payment(
            true,
            true,
            sender,
            appId.address(),
            total,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            appId,
            SEL_NFD_RENEW,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        submit_inner();
    }

    #[avm_sdk::method(name = "enableAutoRenewUsd")]
    pub fn enable_auto_renew_usd(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        maxPriceUsd: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        self.require_scoped_grant(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.assert_owned_by(appId, sender);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_NFD_REGISTRY_GET_CONSTRAINTS,
            false,
            Address::zero(),
            false,
            Address::zero(),
            0,
        );
        submit_inner();
        let constraints = abi_return::<Constraints>();
        avm_sdk::logged_assert!(
            maxPriceUsd >= constraints.segmentPlatformCostInUsd,
            "errNplo"
        );

        let key = AutoRenewalKey {
            wallet: wallet.0,
            nfd: appId.0,
        };
        if !self.autoRenewals.exists(key) {
            submit_standalone_payment(
                sender,
                global::current_application_address(),
                NFD_PLUGIN_AUTO_RENEW_MBR,
                rekey_address(rekeyBack, wallet),
            );
        } else {
            self.hand_back(sender, rekeyBack, wallet);
        }
        self.autoRenewals.set(
            key,
            AutoRenewal {
                maxPriceUsd,
                setAt: global::latest_timestamp(),
                account: sender,
            },
        );
    }

    #[avm_sdk::method(name = "disableAutoRenew")]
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
        avm_sdk::logged_assert!(self.autoRenewals.exists(key), "errNenr");
        let enrolled = self.autoRenewals.get(key);
        let payer = enrolled.account;
        self.autoRenewals.delete(key);
        submit_standalone_payment_no_sender(payer, NFD_PLUGIN_AUTO_RENEW_MBR);
        self.hand_back(sender, rekeyBack, wallet);
    }

    #[avm_sdk::method(name = "autoRenew")]
    pub fn auto_renew(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        maxPrice: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        let key = AutoRenewalKey {
            wallet: wallet.0,
            nfd: appId.0,
        };
        avm_sdk::logged_assert!(self.autoRenewals.exists(key), "errNenr");
        let enrolled = self.autoRenewals.get(key);
        avm_sdk::logged_assert!(enrolled.account == sender, "errNenr");
        self.assert_owned_by(appId, sender);

        let (expiration_bytes, expiration_exists) = intrinsics::app_global_get_ex_bytes(
            appId.0,
            Bytes::from_slice(KEY_NFD_EXPIRATION),
        );
        avm_sdk::logged_assert!(expiration_exists, "errNarn");
        let expiration = expiration_bytes.as_u64();
        avm_sdk::logged_assert!(expiration > 0, "errNarn");
        let now = global::latest_timestamp();
        avm_sdk::logged_assert!(expiration >= now, "errNarn");
        avm_sdk::logged_assert!(
            expiration <= now + NFD_PLUGIN_AUTO_RENEW_WINDOW,
            "errNarn"
        );

        emit_app_call(
            true,
            appId,
            SEL_NFD_GET_RENEW_PRICE,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        submit_inner();
        let price = abi_return::<u64>();
        avm_sdk::logged_assert!(
            price <= maxPrice && price <= self.renewal_limit(appId, enrolled),
            "errNpmx"
        );
        emit_payment(
            true,
            true,
            sender,
            appId.address(),
            price,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            appId,
            SEL_NFD_RENEW,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        submit_inner();
    }

    #[avm_sdk::method(name = "setPrimaryAddress")]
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
        avm_sdk::logged_assert!(self.is_nfd(appId), "errNnfd");
        self.call_nfd_with_rekey(
            appId,
            SEL_NFD_SET_PRIMARY_ADDRESS,
            sender,
            rekeyBack,
            wallet,
        );
        push_arg(fieldName);
        push_arg(address);
        submit_inner();
    }
}
