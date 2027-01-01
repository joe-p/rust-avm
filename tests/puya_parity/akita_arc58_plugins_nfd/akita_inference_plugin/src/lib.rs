//! Port of Akita `InferencePlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/inference/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiCallArgs, AbiPayment, Arc4Codec};
use puya_sdk::{Address, AppId, AssetId, Bytes, DynamicArray, FixedBytes, GlobalState};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const MAX_POLICY_ENTRIES: u64 = 8;

#[puya_sdk::contract(
    name = "InferencePlugin",
    avm_version = 13,
)]
pub struct InferencePlugin {
    registry: GlobalState<AppId>,
}

#[puya_sdk::contract(name = "InferencePlugin")]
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
        puya_sdk::logged_assert!(is_admin_window(wallet, &grant), "errIpdn");
    }

    #[inline(always)]
    fn call_network_with_rekey<A: AbiCallArgs>(
        &self,
        network: AppId,
        selector: puya_sdk::Bytes,
        sender: Address,
        rekey: Address,
        args: A,
    ) {
        AbiCall::new(network, selector)
            .args(args)
            .sender(sender)
            .rekey_to(rekey)
            .submit();
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, registry: AppId) {
        puya_sdk::logged_assert!(registry.0 > 0, "errMreg");
        self.registry.set(registry);
    }

    #[puya_sdk::method]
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
            puya_sdk::logged_assert!(policy.network == network.0, "errIpdn");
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
            puya_sdk::logged_assert!(provider_allowed && asset_allowed, "errIpdn");
            puya_sdk::logged_assert!(maxPrice <= policy.maxPrice, "errIpcp");
        }
        let sender = get_controlled_spending_account(wallet);
        let network_addr = network.address();
        let rekey = rekey_address(rekeyBack, wallet);
        if asset == 0 {
            AbiPayment::new(network_addr, INFERENCE_TICKET_MBR)
                .sender(sender)
                .begin_group()
                .next(AbiPayment::new(network_addr, maxPrice).sender(sender))
                .call(
                    AbiCall::new(network, SEL_INF_NETWORK_OPEN())
                        .args((
                            RawAbiArg(puya_sdk::tx::application_args(4)),
                            RawAbiArg(puya_sdk::tx::application_args(5)),
                            request,
                            RawAbiArg(puya_sdk::tx::application_args(1)),
                        ))
                        .sender(sender)
                        .rekey_to(rekey),
                )
                .submit_ret::<FixedBytes<32>>()
        } else {
            AbiPayment::new(network_addr, INFERENCE_TICKET_MBR)
                .sender(sender)
                .begin_group()
                .next(AbiAssetTransfer::new(AssetId(asset), network_addr, maxPrice).sender(sender))
                .call(
                    AbiCall::new(network, SEL_INF_NETWORK_OPEN())
                        .args((
                            RawAbiArg(puya_sdk::tx::application_args(4)),
                            RawAbiArg(puya_sdk::tx::application_args(5)),
                            request,
                            RawAbiArg(puya_sdk::tx::application_args(1)),
                        ))
                        .sender(sender)
                        .rekey_to(rekey),
                )
                .submit_ret::<FixedBytes<32>>()
        }
    }

    #[puya_sdk::method(name = "openPooled")]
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
            puya_sdk::logged_assert!(policy.network == network.0, "errIpdn");
            puya_sdk::logged_assert!(self.listed(policy.providers, provider), "errIpdn");
            puya_sdk::logged_assert!(maxPrice <= policy.maxPrice, "errIpcp");
        }
        let sender = get_controlled_spending_account(wallet);
        let _ = (pool, subscription);
        AbiPayment::new(network.address(), INFERENCE_TICKET_MBR)
            .sender(sender)
            .begin_group()
            .call(
                AbiCall::new(network, SEL_INF_NETWORK_OPEN_POOLED())
                    .args((
                        RawAbiArg(puya_sdk::tx::application_args(4)),
                        RawAbiArg(puya_sdk::tx::application_args(5)),
                        RawAbiArg(puya_sdk::tx::application_args(6)),
                        request,
                        RawAbiArg(puya_sdk::tx::application_args(8)),
                        RawAbiArg(puya_sdk::tx::application_args(1)),
                    ))
                    .sender(sender)
                    .rekey_to(rekey_address(rekeyBack, wallet)),
            )
            .submit_ret::<FixedBytes<32>>()
    }

    #[puya_sdk::method(name = "setSettings")]
    pub fn set_settings(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        settings: InferenceSettings,
    ) {
        self.require_admin_window(wallet);
        let sender = get_controlled_spending_account(wallet);
        self.call_network_with_rekey(
            network,
            SEL_INF_NETWORK_SET_SETTINGS(),
            sender,
            rekey_address(rekeyBack, wallet),
            (RawAbiArg(puya_sdk::tx::application_args(4)),),
        );
        let _ = settings;
    }

    #[puya_sdk::method(name = "setPaymentAsset")]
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
        AbiPayment::new(network.address(), deposit)
            .sender(sender)
            .begin_group()
            .call(
                AbiCall::new(network, SEL_INF_NETWORK_SET_PAYMENT_ASSET())
                    .args((
                        RawAbiArg(puya_sdk::tx::application_args(4)),
                        RawAbiArg(puya_sdk::tx::application_args(5)),
                    ))
                    .sender(sender)
                    .rekey_to(rekey_address(rekeyBack, wallet)),
            )
            .submit();
        let _ = (asset, allowed);
    }

    #[puya_sdk::method(name = "setProviderStatus")]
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
        self.call_network_with_rekey(
            network,
            SEL_INF_NETWORK_SET_PROVIDER_STATUS(),
            sender,
            rekey_address(rekeyBack, wallet),
            (
                RawAbiArg(puya_sdk::tx::application_args(4)),
                RawAbiArg(puya_sdk::tx::application_args(5)),
            ),
        );
        let _ = (provider, status);
    }

    #[puya_sdk::method]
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
        self.call_network_with_rekey(
            network,
            SEL_INF_NETWORK_SLASH(),
            sender,
            rekey_address(rekeyBack, wallet),
            (
                RawAbiArg(puya_sdk::tx::application_args(4)),
                RawAbiArg(puya_sdk::tx::application_args(5)),
                receiver,
            ),
        );
        let _ = (provider, amount);
    }

    #[puya_sdk::method(name = "setAdmin")]
    pub fn set_admin(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        network: AppId,
        admin: Address,
    ) {
        self.require_admin_window(wallet);
        let sender = get_controlled_spending_account(wallet);
        self.call_network_with_rekey(
            network,
            SEL_INF_NETWORK_SET_ADMIN(),
            sender,
            rekey_address(rekeyBack, wallet),
            (admin,),
        );
    }

    #[puya_sdk::method(name = "validatePolicy", readonly)]
    pub fn validate_policy(&self, body: Bytes) {
        let policy: InferencePolicy = arc4::decode(body);
        puya_sdk::logged_assert!(policy.arc4_encode() == body, "errIpen");
        puya_sdk::logged_assert!(policy.network != 0 && policy.maxPrice > 0, "errIpfl");
        puya_sdk::logged_assert!(
            policy.providers.len() > 0 && policy.providers.len() <= MAX_POLICY_ENTRIES,
            "errIpfl"
        );
        puya_sdk::logged_assert!(
            policy.assets.len() > 0 && policy.assets.len() <= MAX_POLICY_ENTRIES,
            "errIpfl"
        );
        let providers = policy.providers;
        let mut i = 1u64;
        while i < providers.len() {
            puya_sdk::logged_assert!(providers.get(i) > providers.get(i - 1), "errIpfl");
            i += 1;
        }
        let assets = policy.assets;
        let mut j = 1u64;
        while j < assets.len() {
            puya_sdk::logged_assert!(assets.get(j) > assets.get(j - 1), "errIpfl");
            j += 1;
        }
    }
}
