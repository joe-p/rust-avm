//! Port of Akita's `LockedTokenGuildConsensus`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/guilds/consensus/locked-token/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiCall};
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address,
    AppId,
    Arc4Codec,
    Array,
    AssetId,
    Bytes,
    GlobalState,
    global,
    ops,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_GET_INFO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_info)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_GET_TOTALS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_totals)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKING_GET_SETTINGS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_settings)
}

#[puya_sdk::contract(
    name = "LockedTokenGuildConsensus",
    avm_version = 13,
    state_totals(global_bytes = 8, global_uints = 12)
)]
pub struct LockedTokenGuildConsensus {
    // GLOBAL STATE
    #[state(key = "staking_app")]
    staking: GlobalState<AppId>,
    #[state(name = "votingAsset")]
    voting_asset: GlobalState<AssetId>,
    #[state(key = "lock_approvals", name = "minimumApprovals")]
    minimum_approvals: GlobalState<u64>,
    #[state(name = "votingUnit")]
    voting_unit: GlobalState<u64>,

}

impl GuildConsensusState for LockedTokenGuildConsensus {}

#[puya_sdk::contract(
    name = "LockedTokenGuildConsensus",
)]
impl LockedTokenGuildConsensus {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.active_ballots().set(0);
        self.activated().set(false);
    }

    // PRIVATE METHODS ------------------------------------------------------------------------------

    fn validate_guild_settings(&self) {
        let settings = self.guild_settings();
        let mut offset = 0u64;
        let len = settings.len();
        while offset < len {
            self.validate_settings(GuildProposalSettings::arc4_decode_unchecked(
                settings.extract(offset, 48),
            ));
            offset += 48;
        }
    }

    fn locked_power(&self, account: Address, requiredThrough: u64) -> u64 {
        let info: Stake = AbiCall::new(self.staking.value(), STAKING_GET_INFO())
            .args((
                account,
                StakeInfo {
                    asset: self.voting_asset.value().0,
                    r#type: arc4::UInt8::from_u64(STAKING_TYPE_LOCK),
                },
            ))
            .submit_ret::<Stake>();
        if info.expiration <= requiredThrough {
            return 0;
        }
        let remainingTime = info.expiration - global::latest_timestamp();
        if remainingTime < ONE_WEEK {
            return 0;
        }
        let (productHigh, productLow) = ops::mulw(info.amount, remainingTime / ONE_DAY);
        let (tokensHigh, tokensLow, _, _) =
            ops::divmodw(productHigh, productLow, 0, self.voting_unit.value());
        let (powerHigh, powerLow, _, _) =
            ops::divmodw(tokensHigh, tokensLow, 0, ONE_YEAR_IN_DAYS);
        if powerHigh > 0 { MAX_UINT64 } else { powerLow }
    }

    fn eligible_locked_power(&self) -> u64 {
        let mut assets = Array::<u64>::new();
        assets.push(self.voting_asset.value().0);
        let totals: Array<TotalsInfo> =
            AbiCall::new(self.staking.value(), STAKING_GET_TOTALS())
                .args((assets,))
                .submit_ret::<Array<TotalsInfo>>();
        totals.get(0).liveLockedStake / self.voting_unit.value()
    }

    fn maximum_lockup(&self) -> u64 {
        let mut assets = Array::<u64>::new();
        assets.push(self.voting_asset.value().0);
        let settings: Array<SettingsCheck> =
            AbiCall::new(self.staking.value(), STAKING_GET_SETTINGS())
                .args((assets,))
                .submit_ret::<Array<SettingsCheck>>();
        let first = settings.get(0);
        if first.exists { first.value } else { ONE_YEAR }
    }

    fn requirements_for_proposal(
        &self,
        requirements: GuildConsensusRequirements,
    ) -> GuildConsensusRequirements {
        let mut result = requirements;
        puya_sdk::logged_assert!(
            result.participation == 0,
            "errGset"
        );
        let minimum_approvals = self.minimum_approvals.value();
        if minimum_approvals > result.minimumApprovals {
            result.minimumApprovals = minimum_approvals;
        }
        result
    }

    fn validate_configuration(&self) {
        puya_sdk::logged_assert!(
            self.eligible_locked_power() > 0,
            "errGsnp"
        );
        puya_sdk::logged_assert!(
            self.maximum_lockup() > ONE_WEEK,
            "errGstk"
        );
        puya_sdk::logged_assert!(
            self.minimum_approvals.value() > 0,
            "errGset"
        );
        self.validate_guild_settings();
    }

    fn configure_locked_token(&self, staking: AppId, asset: AssetId, minimumApprovals: u64) {
        puya_sdk::logged_assert!(staking.0 > 0, "errGstk");
        puya_sdk::logged_assert!(
            asset.0 > 0 && asset.total() > 0,
            "errGast"
        );
        let decimals = asset.decimals();
        puya_sdk::logged_assert!(
            decimals <= MAX_LOCKED_TOKEN_DECIMALS,
            "errGast"
        );
        puya_sdk::logged_assert!(
            minimumApprovals > 0,
            "errGset"
        );
        self.staking.set(staking);
        self.voting_asset.set(asset);
        self.voting_unit.set(ops::exp(10, decimals));
        self.minimum_approvals.set(minimumApprovals);
    }

    fn validate_consensus_action(&self, data: Bytes) -> u64 {
        let code = consensus_action_code(data);
        if code == LOCKED_TOKEN_ACTION_SET_MINIMUM_APPROVALS {
            let action = <ConsensusActionSetMinimumApprovals as Arc4Codec>::arc4_decode(
                consensus_action_payload(data),
            );
            puya_sdk::logged_assert!(
                action.minimumApprovals > 0,
                "errGset"
            );
            return 0;
        }
        puya_sdk::logged_err!("errGcac");
    }

    // READ ONLY METHODS ----------------------------------------------------------------------------

    #[puya_sdk::method(name = "validateSettings", readonly)]
    pub fn validate_settings(&self, settings: GuildProposalSettings) {
        validate_settings_base(settings);
        puya_sdk::logged_assert!(
            settings.participation == 0 && settings.duration < self.maximum_lockup(),
            "errGset"
        );
    }

    // CONSENSUS METHODS ----------------------------------------------------------------------------

    #[puya_sdk::method(name = "validateActivation")]
    pub fn validate_activation(&self) {
        self.require_guild();
        self.validate_configuration();
        self.activated().set(true);
    }

    #[puya_sdk::method(name = "openProposal")]
    pub fn open_proposal(
        &self,
        mbrPayment: PaymentTransaction,
        proposalID: u64,
        votingEnd: u64,
        requirements: GuildConsensusRequirements,
    ) {
        let proposalRequirements = self.requirements_for_proposal(requirements);
        self.require_guild();
        open_ballot_impl(
            self.guild().value(),
            self.ballots(),
            mbrPayment,
            proposalID,
            votingEnd,
            proposalRequirements,
            0,
            self.ballot_mbr(),
        );
        self.active_ballots().set(self.active_ballots().value() + 1);
    }

    #[puya_sdk::method(name = "resolveProposal")]
    pub fn resolve_proposal(&self, proposalID: u64) -> GuildConsensusResult {
        self.require_guild();
        let result = resolve_ballot_impl(self.ballots(), proposalID);
        self.active_ballots().set(self.active_ballots().value() - 1);
        result
    }

    #[puya_sdk::method(name = "vote")]
    pub fn vote(
        &self,
        mbrPayment: PaymentTransaction,
        voter: Address,
        proposalID: u64,
        vote: arc4::UInt8,
        evidence: Bytes,
    ) {
        let _ = evidence;
        self.require_guild();
        puya_sdk::logged_assert!(
            self.ballots().exists(proposalID),
            "errGprp"
        );
        let voting_end = self.ballots().get(proposalID).votingEnd;
        record_vote_impl(
            self.guild().value(),
            self.ballots(),
            self.votes(),
            mbrPayment,
            voter,
            proposalID,
            vote,
            self.locked_power(voter, voting_end),
        );
    }

    #[puya_sdk::method(name = "proposalPower", readonly)]
    pub fn proposal_power(&self, account: Address, evidence: Bytes, requiredThrough: u64) -> u64 {
        let _ = evidence;
        self.locked_power(account, requiredThrough)
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, governanceConfig: Bytes) {
        let config = <LockedTokenConsensusConfig as Arc4Codec>::arc4_decode(governanceConfig);
        self.initialize_consensus();
        self.configure_locked_token(
            AppId(config.staking),
            AssetId(config.asset),
            config.minimumApprovals,
        );
    }

    // DRAFT CONFIGURATION --------------------------------------------------------------------------

    #[puya_sdk::method(name = "configurationMbr", readonly)]
    pub fn configuration_mbr(&self, config: Bytes) -> u64 {
        config.len() * 0
    }

    #[puya_sdk::method(name = "configure")]
    pub fn configure(&self, mbrPayment: PaymentTransaction, config: Bytes) {
        self.require_guild();
        puya_sdk::logged_assert!(
            payment_matches(
                mbrPayment,
                self.guild().value().address(),
                global::current_application_address(),
                0,
            ),
            "errGpay"
        );
        let configuration =
            <LockedTokenConsensusConfig as Arc4Codec>::arc4_decode(config);
        self.configure_locked_token(
            AppId(configuration.staking),
            AssetId(configuration.asset),
            configuration.minimumApprovals,
        );
    }

    // GOVERNED ADMINISTRATION ----------------------------------------------------------------------

    #[puya_sdk::method(name = "consensusActionMbr", readonly)]
    pub fn consensus_action_mbr(&self, data: Bytes) -> u64 {
        self.validate_consensus_action(data)
    }

    #[puya_sdk::method(name = "applyConsensusAction")]
    pub fn apply_consensus_action(&self, mbrPayment: PaymentTransaction, proposalID: u64, data: Bytes) {
        self.require_guild();
        let amount = self.validate_consensus_action(data);
        puya_sdk::logged_assert!(
            payment_matches(
                mbrPayment,
                self.guild().value().address(),
                global::current_application_address(),
                amount,
            ),
            "errGpay"
        );
        let minimumApprovals = arc4::decode_unchecked::<ConsensusActionSetMinimumApprovals>(
            consensus_action_payload(data),
        )
        .minimumApprovals;
        puya_sdk::logged_assert!(
            minimumApprovals <= self.demonstrated_approvals(proposalID),
            "errGlko"
        );
        self.minimum_approvals.set(minimumApprovals);
    }

}

impl GuildConsensusBase for LockedTokenGuildConsensus {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait StakingAbi {
    #[puya_sdk::method(name = "getInfo")]
    fn get_info(&self, arg0: puya_sdk::Address, arg1: (u64, u8)) -> (u64, u64, u64, u64);
    #[puya_sdk::method(name = "getTotals")]
    fn get_totals(&self, arg0: puya_sdk::DynamicArray<u64>) -> puya_sdk::DynamicArray<(u64, u64, u64)>;
    #[puya_sdk::method(name = "getSettings")]
    fn get_settings(&self, arg0: puya_sdk::DynamicArray<u64>) -> puya_sdk::DynamicArray<(u64, bool)>;
}

#[allow(dead_code, non_camel_case_types)]
struct StakingAbiMarker;
impl StakingAbi for StakingAbiMarker {}

