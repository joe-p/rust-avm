//! Port of Akita's `AkitaSocialImpact` (`social/impact.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiCall, AbiPayment};
use avm_sdk::gtxn::PaymentTxn;
use avm_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, GlobalState, String, global, intrinsics, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

struct SubscriptionState {
    active: bool,
    serviceID: u64,
    streak: u64,
}

#[avm_sdk::contract(
    name = "AkitaSocialImpact",
    state_totals(global_bytes = 1, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct AkitaSocialImpact {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,

    #[state(key_prefix = "m")]
    meta: BoxMap<Address, ImpactMetaValue>,
    #[state(key_prefix = "s")]
    subscriptionStateModifier: BoxMap<u64, u64>,
}

#[avm_sdk::contract(name = "AkitaSocialImpact")]
impl AkitaSocialImpact {
    fn user_holds(&self, account: Address, nft: AssetId) -> bool {
        intrinsics::asset_holding_balance(account, nft).0 > 0
    }

    fn is_subscribed(&self, address: Address, id: u64) -> SubscriptionState {
        let subscriptions = get_akita_app_list(self.akitaDAO.value()).subscriptions;
        let info = arc4::abi_call_ret::<_, SubscriptionInfoWithExistence>(
            AppId(subscriptions),
            SEL_SUBSCRIPTIONS_GET_SUBSCRIPTION,
            (SubscriptionKey { address, id },),
        );

        if !info.exists {
            return SubscriptionState {
                active: false,
                serviceID: 0,
                streak: 0,
            };
        }

        let to_akita =
            info.recipient == get_akita_dao_wallet_address(self.akitaDAO.value());
        let not_donating = info.serviceID != 0;
        let not_stale = subscription_paid_up(info.startDate, info.interval, info.lastPayment);

        SubscriptionState {
            active: to_akita && not_donating && not_stale,
            serviceID: info.serviceID,
            streak: info.streak,
        }
    }

    fn is_nfd(&self, nfd_app: AppId) -> bool {
        let (nfd_name_bytes, _) =
            intrinsics::app_global_get_ex_bytes(nfd_app.0, Bytes::from_slice(NFD_GLOBAL_STATE_KEY_NAME));
        let registry = get_other_app_list(self.akitaDAO.value()).nfdRegistry;
        arc4::abi_call_ret::<_, bool>(
            AppId(registry),
            SEL_NFD_REGISTRY_IS_VALID_NFD_APP_ID,
            (String::from_bytes_unchecked(nfd_name_bytes), nfd_app.0),
        )
    }

    fn address_verified_on_nfd(&self, account: Address, nfd_app: AppId) -> bool {
        let ca_algo_data = arc4::abi_call_ret::<_, Bytes>(
            nfd_app,
            SEL_NFD_READ_FIELD,
            (Bytes::from_slice(NFD_META_KEY_VERIFIED_ADDRESSES),),
        );

        let mut i: u64 = 0;
        while i < ca_algo_data.len() {
            let addr = ca_algo_data.slice_clamped(i, i + 32);
            if addr != Address::zero().as_bytes() && addr == account.as_bytes() {
                return true;
            }
            i += 32;
        }
        false
    }

    fn is_akita_nft(&self, akita_nft: AssetId) -> bool {
        akita_nft.creator() == avm_sdk::address!("AKCTRDK4OWNWHTPH4XPKLNWNLZ333VE35SKQ4FGQK3ZJA4FIHCLTRG3PFI")
    }

    fn user_impact(&self, account: Address, include_social: bool) -> u64 {
        let social_impact = if include_social {
            self.get_social_impact_score(account)
        } else {
            0
        };
        self.user_impact_with_social(account, social_impact)
    }

    fn user_impact_with_social(&self, account: Address, social_impact: u64) -> u64 {
        let mut subscription_index: u64 = 0;
        let mut nfd: u64 = 0;
        let mut akita_nft: u64 = 0;

        if self.meta.exists(account) {
            let meta = self.meta.get(account);
            subscription_index = meta.subscriptionIndex;
            nfd = meta.NFD;
            akita_nft = meta.akitaNFT;
        }

        let staked_akta_impact = self.get_staking_impact_score(account);
        let subscriber_impact = self.get_subscriber_impact_score(account, subscription_index);
        let nfd_score = if nfd != 0 {
            self.get_nfd_impact_score(account)
        } else {
            0
        };
        let held_akta_impact = self.get_held_akta_impact_score(account);
        let nft_impact = if akita_nft != 0 {
            self.get_nft_impact_score(account, AssetId(akita_nft))
        } else {
            0
        };

        let total = staked_akta_impact
            + subscriber_impact
            + social_impact
            + nfd_score
            + held_akta_impact
            + nft_impact;
        if total == 0 { 1 } else { total }
    }

    fn calculate_social_impact(&self, inputs: SocialImpactInputs) -> u64 {
        if !inputs.hasMeta {
            return 0;
        }

        let mut social_impact: u64 = 0;

        if inputs.streak >= 60 {
            social_impact += 100;
        } else {
            social_impact += (inputs.streak * 100) / 60;
        }

        let account_age = global::latest_timestamp() - inputs.startDate;
        if account_age >= TWO_YEARS {
            social_impact += 75;
        } else {
            social_impact += (account_age * 75) / TWO_YEARS;
        }

        if inputs.voteCount > 0 {
            let mut vote_impact = (inputs.voteCount * 75) / 100_000;
            if vote_impact > 75 {
                vote_impact = 75;
            }
            if inputs.isNegative {
                if social_impact > vote_impact {
                    social_impact -= vote_impact;
                } else {
                    social_impact = 0;
                }
            } else {
                social_impact += vote_impact;
            }
        }

        social_impact
    }

    fn calculate_staking_impact_score(&self, amount: u64, weighted_age: u64) -> u64 {
        if amount < TEN_THOUSAND_AKITA || weighted_age < THIRTY_DAYS {
            return 0;
        }
        let amt_capped = if amount >= TWO_HUNDRED_THOUSAND_AKITA {
            TWO_HUNDRED_THOUSAND_AKITA
        } else {
            amount
        };
        let max_score = (amt_capped * 250) / TWO_HUNDRED_THOUSAND_AKITA;
        let time_capped = if weighted_age >= ONE_YEAR {
            ONE_YEAR
        } else {
            weighted_age
        };
        (time_capped * max_score) / ONE_YEAR
    }

    fn get_staking_impact_score(&self, account: Address) -> u64 {
        let akta = get_akita_assets(self.akitaDAO.value()).akta;
        if akta == 0 {
            return 0;
        }
        let staking = get_akita_app_list(self.akitaDAO.value()).staking;
        let weighted_stake = arc4::abi_call_ret::<_, WeightedStake>(
            AppId(staking),
            SEL_STAKING_GET_APP_WEIGHTED_STAKE,
            (global::current_application_id().0, account, akta, true),
        );
        self.calculate_staking_impact_score(weighted_stake.amount, weighted_stake.weightedAge)
    }

    fn get_held_akta_impact_score(&self, account: Address) -> u64 {
        let akta = get_akita_assets(self.akitaDAO.value()).akta;
        if akta == 0 {
            return 0;
        }
        let balance = intrinsics::asset_holding_balance(account, AssetId(akta)).0;
        if balance < TEN_THOUSAND_AKITA {
            return 0;
        }
        let capped = if balance >= ONE_MILLION_AKITA {
            ONE_MILLION_AKITA
        } else {
            balance
        };
        (capped * 50) / ONE_MILLION_AKITA
    }

    fn get_subscriber_impact_score(&self, account: Address, subscription_index: u64) -> u64 {
        let mut subscriber_impact: u64 = 0;
        let subscription_state = self.is_subscribed(account, subscription_index);

        if !subscription_state.active
            || !self
                .subscriptionStateModifier
                .exists(subscription_state.serviceID)
        {
            return subscriber_impact;
        }

        let modifier = self
            .subscriptionStateModifier
            .get(subscription_state.serviceID);

        if subscription_state.streak >= 12 {
            subscriber_impact += 250 / modifier;
        } else {
            subscriber_impact += (subscription_state.streak * 20) / modifier;
        }

        subscriber_impact
    }

    fn get_social_impact_score(&self, address: Address) -> u64 {
        let social = get_akita_social_app_list(self.akitaDAO.value()).social;
        let inputs = arc4::abi_call_ret::<_, SocialImpactInputs>(
            AppId(social),
            SEL_SOCIAL_GET_SOCIAL_IMPACT_INPUTS,
            (address,),
        );
        self.calculate_social_impact(inputs)
    }

    fn nfd_read_field(&self, nfd_app: AppId, field: &[u8]) -> Bytes {
        arc4::abi_call_ret::<_, Bytes>(
            nfd_app,
            SEL_NFD_READ_FIELD,
            (Bytes::from_slice(field),),
        )
    }

    fn calc_nfd_impact_score(&self, nfd_app: AppId) -> u64 {
        let mut nfd_impact: u64 = 50;

        let (parent_bytes, parent_exists) = intrinsics::app_global_get_ex_bytes(
            nfd_app.0,
            Bytes::from_slice(NFD_GLOBAL_STATE_KEY_PARENT_APP_ID),
        );
        if parent_exists
            && intrinsics::btoi(parent_bytes)
                == get_other_app_list(self.akitaDAO.value()).akitaNfd
        {
            nfd_impact += 50;
        }

        let version = ts_app_global_bytes(nfd_app.0, NFD_GLOBAL_STATE_KEY_VERSION)
            .slice_clamped(0, 2);
        if version != Bytes::from_slice(b"3.") {
            return nfd_impact;
        }

        let domain = self.nfd_read_field(nfd_app, NFD_META_KEY_VERIFIED_DOMAIN);
        let twitter = self.nfd_read_field(nfd_app, NFD_META_KEY_VERIFIED_TWITTER);
        let discord = self.nfd_read_field(nfd_app, NFD_META_KEY_VERIFIED_DISCORD);
        let telegram = self.nfd_read_field(nfd_app, NFD_META_KEY_VERIFIED_TELEGRAM);

        if domain.len() > 0 {
            nfd_impact += 10;
        }
        if twitter.len() > 0 {
            nfd_impact += 20;
        }
        if discord.len() > 0 {
            nfd_impact += 10;
        }
        if telegram.len() > 0 {
            nfd_impact += 10;
        }

        nfd_impact
    }

    fn get_nfd_impact_score(&self, account: Address) -> u64 {
        let meta = self.meta.get(account);
        let (time_changed_bytes, exists) = intrinsics::app_global_get_ex_bytes(
            meta.NFD,
            Bytes::from_slice(NFD_GLOBAL_STATE_KEY_TIME_CHANGED),
        );
        if !exists || intrinsics::btoi(time_changed_bytes) != meta.nfdTimeChanged {
            return 0;
        }
        meta.nfdImpact
    }

    fn get_nft_impact_score(&self, account: Address, asset: AssetId) -> u64 {
        let prefix = asset.unit_name().slice_clamped(0, 3);
        let balance = intrinsics::asset_holding_balance(account, asset).0;
        if asset.creator()
            == avm_sdk::address!("AKCTRDK4OWNWHTPH4XPKLNWNLZ333VE35SKQ4FGQK3ZJA4FIHCLTRG3PFI")
            && balance > 0
        {
            if prefix == Bytes::from_slice(AKITA_COLLECTIONS_PREFIX_AKC) {
                return 50;
            }
            if prefix == Bytes::from_slice(AKITA_COLLECTIONS_PREFIX_AOG) {
                return 25;
            }
        }
        0
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, akitaDAO: u64, version: String) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn cacheMeta(
        &self,
        address: Address,
        subscriptionIndex: u64,
        NFDAppID: u64,
        akitaAssetID: u64,
    ) -> u64 {
        avm_sdk::logged_assert!(
            tx::sender()
                == AppId(get_akita_social_app_list(self.akitaDAO.value()).social).address(),
            "errNsoc"
        );

        if subscriptionIndex != 0 {
            avm_sdk::logged_assert!(
                self.is_subscribed(address, subscriptionIndex).active,
                "errNsub"
            );
        }

        let mut nfdTimeChanged: u64 = 0;
        let mut nfdImpact: u64 = 0;
        if NFDAppID != 0 {
            let nfdApp = AppId(NFDAppID);
            avm_sdk::logged_assert!(self.is_nfd(nfdApp), "errNnfd");
            avm_sdk::logged_assert!(
                self.address_verified_on_nfd(address, nfdApp),
                "errNonf"
            );
            let (timeChangedBytes, _) = intrinsics::app_global_get_ex_bytes(
                nfdApp.0,
                Bytes::from_slice(NFD_GLOBAL_STATE_KEY_TIME_CHANGED),
            );
            nfdTimeChanged = intrinsics::btoi(timeChangedBytes);
            nfdImpact = self.calc_nfd_impact_score(nfdApp);
        }

        if akitaAssetID != 0 {
            let akitaNFT = AssetId(akitaAssetID);
            avm_sdk::logged_assert!(self.is_akita_nft(akitaNFT), "errNant");
            avm_sdk::logged_assert!(self.user_holds(address, akitaNFT), "errNont");
        }

        self.meta.set(
            address,
            ImpactMetaValue {
                subscriptionIndex,
                NFD: NFDAppID,
                nfdTimeChanged,
                nfdImpact,
                akitaNFT: akitaAssetID,
            },
        );

        nfdImpact
    }

    #[avm_sdk::method]
    pub fn refreshNFD(&self, address: Address) -> u64 {
        let mut meta = self.meta.get(address);
        avm_sdk::logged_assert!(meta.NFD != 0, "errInfd");

        let nfdApp = AppId(meta.NFD);
        avm_sdk::logged_assert!(self.is_nfd(nfdApp), "errNnfd");
        avm_sdk::logged_assert!(
            self.address_verified_on_nfd(address, nfdApp),
            "errNonf"
        );

        let (timeChangedBytes, _) = intrinsics::app_global_get_ex_bytes(
            nfdApp.0,
            Bytes::from_slice(NFD_GLOBAL_STATE_KEY_TIME_CHANGED),
        );
        meta.nfdTimeChanged = intrinsics::btoi(timeChangedBytes);
        meta.nfdImpact = self.calc_nfd_impact_score(nfdApp);
        self.meta.set(address, meta);

        meta.nfdImpact
    }

    #[avm_sdk::method]
    pub fn updateSubscriptionStateModifier(
        &self,
        payment: PaymentTxn,
        subscriptionIndex: u64,
        newModifier: u64,
    ) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        avm_sdk::logged_assert!(newModifier > 0, "errImod");

        self.subscriptionStateModifier
            .set(subscriptionIndex, newModifier);

        assert_exact_payment(
            payment,
            global::current_application_address(),
            SUBSCRIPTION_STATE_MODIFIER_MBR,
        );
    }

    #[avm_sdk::method]
    pub fn commitStakingImpact(
        &self,
        payment: PaymentTxn,
        amount: u64,
        inheritRoot: bool,
    ) {
        let staking = AppId(get_akita_app_list(self.akitaDAO.value()).staking);
        let akta = get_akita_assets(self.akitaDAO.value()).akta;
        let cost = arc4::abi_call_ret::<_, u64>(
            staking,
            SEL_STAKING_APP_STAKE_COST,
            (tx::sender(), akta),
        );

        assert_exact_payment(payment, global::current_application_address(), cost);

        AbiCall::new(staking, SEL_STAKING_COMMIT_APP_SOFT_STAKE)
            .txns((AbiPayment::new(staking.address(), cost),))
            .args((tx::sender(), akta, amount, inheritRoot))
            .submit();
    }

    #[avm_sdk::method]
    pub fn checkpointStakingImpact(&self, address: Address) -> StakeCheck {
        let staking = get_akita_app_list(self.akitaDAO.value()).staking;
        let akta = get_akita_assets(self.akitaDAO.value()).akta;
        arc4::abi_call_ret::<_, StakeCheck>(
            AppId(staking),
            SEL_STAKING_CHECKPOINT_APP_SOFT_STAKE,
            (global::current_application_id().0, address, akta),
        )
    }

    #[avm_sdk::method(readonly)]
    pub fn stakingImpactCost(&self, address: Address) -> u64 {
        let staking = get_akita_app_list(self.akitaDAO.value()).staking;
        let akta = get_akita_assets(self.akitaDAO.value()).akta;
        arc4::abi_call_ret::<_, u64>(
            AppId(staking),
            SEL_STAKING_APP_STAKE_COST,
            (address, akta),
        )
    }

    #[avm_sdk::method(readonly)]
    pub fn getUserImpactWithoutSocial(&self, address: Address) -> u64 {
        self.user_impact(address, false)
    }

    #[avm_sdk::method(readonly)]
    pub fn getUserImpact(&self, address: Address) -> u64 {
        self.user_impact(address, true)
    }

    #[avm_sdk::method(readonly)]
    pub fn getUserImpactWithInputs(
        &self,
        address: Address,
        inputs: SocialImpactInputs,
    ) -> u64 {
        avm_sdk::logged_assert!(
            tx::sender()
                == AppId(get_akita_social_app_list(self.akitaDAO.value()).social).address(),
            "errNsoc"
        );
        let social_impact = self.calculate_social_impact(inputs);
        self.user_impact_with_social(address, social_impact)
    }

    #[avm_sdk::method(readonly)]
    pub fn calculateSocialImpactScore(&self, inputs: SocialImpactInputs) -> u64 {
        avm_sdk::logged_assert!(
            tx::sender()
                == AppId(get_akita_social_app_list(self.akitaDAO.value()).social).address(),
            "errNsoc"
        );
        self.calculate_social_impact(inputs)
    }

    #[avm_sdk::method(readonly)]
    pub fn getMeta(&self, user: Address) -> ImpactMetaValue {
        self.meta.get(user)
    }

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        let dao = self.akitaDAO.value();
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(dao),
            "errNdao"
        );
        let update_plugin = get_plugin_app_list(dao).update;
        avm_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
