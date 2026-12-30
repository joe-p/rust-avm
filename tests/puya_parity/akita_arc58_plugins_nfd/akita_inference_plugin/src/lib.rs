//! Port of Akita `InferencePlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/inference/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, Arc4Codec};
use avm_sdk::{
    Address, AppId, AssetId, Bytes, DynamicArray, FixedBytes, GlobalState,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const MAX_POLICY_ENTRIES: u64 = 8;

#[avm_sdk::contract(
    name = "InferencePlugin",
    avm_version = 13,
    state_totals(global_bytes = 0, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct InferencePlugin {
    #[state(key = "registry")]
    registry: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "InferencePlugin")]
impl InferencePlugin {
    fn listed(&self, list: DynamicArray<u64>, value: u64) -> bool {
        let len = list.len();
        let mut i = 0u64;
        while i < len {
            if list.get(i) == value {
                return true;
            }
            i += 1;
        }
        false
    }

    fn require_admin_window(&self, wallet: AppId) {
        let grant = grant_context(wallet);
        avm_sdk::logged_assert!(is_admin_window(wallet, &grant), "errIpdn");
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, registry: AppId) {
        avm_sdk::logged_assert!(registry.0 > 0, "errMreg");
        self.registry.set(registry);
    }

    #[avm_sdk::method]
    pub fn open(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        provider: u64,
        asset: u64,
        maxPrice: u64,
        request: FixedBytes<32>,
    ) -> FixedBytes<32> {
        let grant = grant_context(wallet);
        if !is_admin_window(wallet, &grant) {
            let body = policy_body(wallet, &grant, self.registry.get());
            let policy: InferencePolicy = arc4::decode(body);
            avm_sdk::logged_assert!(policy.network == network.0, "errIpdn");
            let provider_allowed = self.listed(policy.providers, provider);
            let mut asset_allowed = false;
            let assets = policy.assets;
            let mut i = 0u64;
            while i < assets.len() {
                if assets.get(i) == asset {
                    asset_allowed = true;
                }
                i += 1;
            }
            avm_sdk::logged_assert!(provider_allowed && asset_allowed, "errIpdn");
            avm_sdk::logged_assert!(maxPrice <= policy.maxPrice, "errIpcp");
        }
        let sender = get_controlled_spending_account(wallet);
        let network_addr = network.address();
        let rekey = rekey_address(rekeyBack, wallet);
        if asset == 0 {
            emit_payment(
                true,
                true,
                sender,
                network_addr,
                INFERENCE_TICKET_MBR,
                false,
                Address::zero(),
            );
            emit_payment(
                false,
                true,
                sender,
                network_addr,
                maxPrice,
                false,
                Address::zero(),
            );
            emit_app_call(
                false,
                network,
                SEL_INF_NETWORK_OPEN,
                true,
                sender,
                true,
                rekey,
                0,
            );
            push_arg(provider);
            push_arg(asset);
            push_arg(request);
            push_arg(wallet.0);
            submit_inner();
            abi_return::<FixedBytes<32>>()
        } else {
            emit_payment(
                true,
                true,
                sender,
                network_addr,
                INFERENCE_TICKET_MBR,
                false,
                Address::zero(),
            );
            emit_asset_transfer(
                false,
                true,
                sender,
                AssetId(asset),
                network_addr,
                maxPrice,
                false,
                Address::zero(),
            );
            emit_app_call(
                false,
                network,
                SEL_INF_NETWORK_OPEN,
                true,
                sender,
                true,
                rekey,
                0,
            );
            push_arg(provider);
            push_arg(asset);
            push_arg(request);
            push_arg(wallet.0);
            submit_inner();
            abi_return::<FixedBytes<32>>()
        }
    }

    #[avm_sdk::method(name = "openPooled")]
    pub fn open_pooled(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        pool: u64,
        provider: u64,
        maxPrice: u64,
        request: FixedBytes<32>,
        subscription: SubscriptionKey,
    ) -> FixedBytes<32> {
        let grant = grant_context(wallet);
        if !is_admin_window(wallet, &grant) {
            let body = policy_body(wallet, &grant, self.registry.get());
            let policy: InferencePolicy = arc4::decode(body);
            avm_sdk::logged_assert!(policy.network == network.0, "errIpdn");
            avm_sdk::logged_assert!(self.listed(policy.providers, provider), "errIpdn");
            avm_sdk::logged_assert!(maxPrice <= policy.maxPrice, "errIpcp");
        }
        let sender = get_controlled_spending_account(wallet);
        emit_payment(
            true,
            true,
            sender,
            network.address(),
            INFERENCE_TICKET_MBR,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            network,
            SEL_INF_NETWORK_OPEN_POOLED,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(pool);
        push_arg(provider);
        push_arg(maxPrice);
        push_arg(request);
        push_arg(subscription);
        push_arg(wallet.0);
        submit_inner();
        abi_return::<FixedBytes<32>>()
    }

    #[avm_sdk::method(name = "setSettings")]
    pub fn set_settings(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        settings: InferenceSettings,
    ) {
        self.require_admin_window(wallet);
        let sender = get_controlled_spending_account(wallet);
        emit_app_call(
            true,
            network,
            SEL_INF_NETWORK_SET_SETTINGS,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(settings);
        submit_inner();
    }

    #[avm_sdk::method(name = "setPaymentAsset")]
    pub fn set_payment_asset(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        asset: u64,
        allowed: bool,
        newBox: bool,
    ) {
        self.require_admin_window(wallet);
        let sender = get_controlled_spending_account(wallet);
        let deposit = if newBox { INFERENCE_ASSET_MBR } else { 0 };
        emit_payment(
            true,
            true,
            sender,
            network.address(),
            deposit,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            network,
            SEL_INF_NETWORK_SET_PAYMENT_ASSET,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(asset);
        push_arg(allowed);
        submit_inner();
    }

    #[avm_sdk::method(name = "setProviderStatus")]
    pub fn set_provider_status(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        provider: u64,
        status: u64,
    ) {
        self.require_admin_window(wallet);
        let sender = get_controlled_spending_account(wallet);
        emit_app_call(
            true,
            network,
            SEL_INF_NETWORK_SET_PROVIDER_STATUS,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(provider);
        push_arg(status);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn slash(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        provider: u64,
        amount: u64,
        receiver: Address,
    ) {
        self.require_admin_window(wallet);
        let sender = get_controlled_spending_account(wallet);
        emit_app_call(
            true,
            network,
            SEL_INF_NETWORK_SLASH,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(provider);
        push_arg(amount);
        push_arg(receiver);
        submit_inner();
    }

    #[avm_sdk::method(name = "setAdmin")]
    pub fn set_admin(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        admin: Address,
    ) {
        self.require_admin_window(wallet);
        let sender = get_controlled_spending_account(wallet);
        emit_app_call(
            true,
            network,
            SEL_INF_NETWORK_SET_ADMIN,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(admin);
        submit_inner();
    }

    #[avm_sdk::method(name = "validatePolicy", readonly)]
    pub fn validate_policy(&self, body: Bytes) {
        let policy: InferencePolicy = arc4::decode(body);
        avm_sdk::logged_assert!(policy.arc4_encode() == body, "errIpen");
        avm_sdk::logged_assert!(policy.network != 0 && policy.maxPrice > 0, "errIpfl");
        avm_sdk::logged_assert!(
            policy.providers.len() > 0 && policy.providers.len() <= MAX_POLICY_ENTRIES,
            "errIpfl"
        );
        avm_sdk::logged_assert!(
            policy.assets.len() > 0 && policy.assets.len() <= MAX_POLICY_ENTRIES,
            "errIpfl"
        );
        let providers = policy.providers;
        let mut i = 1u64;
        while i < providers.len() {
            avm_sdk::logged_assert!(providers.get(i) > providers.get(i - 1), "errIpfl");
            i += 1;
        }
        let assets = policy.assets;
        let mut j = 1u64;
        while j < assets.len() {
            avm_sdk::logged_assert!(assets.get(j) > assets.get(j - 1), "errIpfl");
            j += 1;
        }
    }
}
