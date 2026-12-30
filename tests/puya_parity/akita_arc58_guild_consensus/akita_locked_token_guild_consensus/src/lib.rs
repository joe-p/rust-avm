//! Port of Akita's `LockedTokenGuildConsensus`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/guilds/consensus/locked-token/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiCall};
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, BoxMap, Bytes, GlobalState, global, intrinsics,
    ops,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const STAKING_GET_INFO: &[u8; 4] =
    avm_sdk::selector!("getInfo(address,(uint64,uint8))(uint64,uint64,uint64,uint64)");
const STAKING_GET_TOTALS: &[u8; 4] =
    avm_sdk::selector!("getTotals(uint64[])(uint64,uint64,uint64)[]");
const STAKING_GET_SETTINGS: &[u8; 4] =
    avm_sdk::selector!("getSettings(uint64[])(uint64,bool)[]");

#[avm_sdk::contract(
    name = "LockedTokenGuildConsensus",
    avm_version = 13,
    state_totals(global_bytes = 8, global_uints = 12, local_bytes = 0, local_uints = 0)
)]
pub struct LockedTokenGuildConsensus {
    // GLOBAL STATE
    #[state(key = "guild")]
    guild: GlobalState<AppId>,
    #[state(key = "active_ballots")]
    activeBallots: GlobalState<u64>,
    #[state(key = "activated")]
    activated: GlobalState<bool>,
    #[state(key = "staking_app")]
    staking: GlobalState<AppId>,
    #[state(key = "voting_asset")]
    votingAsset: GlobalState<AssetId>,
    #[state(key = "lock_approvals")]
    minimumApprovals: GlobalState<u64>,
    #[state(key = "voting_unit")]
    votingUnit: GlobalState<u64>,

    // BOXES
    #[state(key_prefix = "b")]
    ballots: BoxMap<u64, GuildConsensusBallot>,
    #[state(key_prefix = "v")]
    votes: BoxMap<GuildVoteKey, GuildVote>,
}

#[avm_sdk::contract(name = "LockedTokenGuildConsensus")]
impl LockedTokenGuildConsensus {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.activeBallots.set(0);
        self.activated.set(false);
    }

    // PRIVATE METHODS ------------------------------------------------------------------------------

    fn initialize_consensus(&self) {
        avm_sdk::logged_assert!(
            global::caller_application_id().0 != 0
                && global::caller_application_address() == global::creator_address(),
            "errGfac"
        );
    }

    fn require_guild(&self) {
        let (guild, has_guild) = self.guild.maybe();
        avm_sdk::logged_assert!(
            has_guild && global::caller_application_id() == guild,
            "errGprp"
        );
    }

    fn guild_settings(&self) -> Array<GuildProposalSettings> {
        read_guild_settings(self.guild.value())
    }

    fn validate_guild_settings(&self) {
        let settings = self.guild_settings();
        let mut i = 0u64;
        while i < settings.len() {
            self.validate_settings(settings.get(i));
            i += 1;
        }
    }

    fn locked_power(&self, account: Address, requiredThrough: u64) -> u64 {
        let info: Stake = AbiCall::new(self.staking.value(), STAKING_GET_INFO)
            .args((
                account,
                StakeInfo {
                    asset: self.votingAsset.value().0,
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
            ops::divmodw(productHigh, productLow, 0, self.votingUnit.value());
        let (powerHigh, powerLow, _, _) =
            ops::divmodw(tokensHigh, tokensLow, 0, ONE_YEAR_IN_DAYS);
        if powerHigh > 0 { MAX_UINT64 } else { powerLow }
    }

    fn eligible_locked_power(&self) -> u64 {
        let mut assets = Array::<u64>::new();
        assets.push(self.votingAsset.value().0);
        let totals: Array<TotalsInfo> =
            AbiCall::new(self.staking.value(), STAKING_GET_TOTALS)
                .args((assets,))
                .submit_ret::<Array<TotalsInfo>>();
        totals.get(0).liveLockedStake / self.votingUnit.value()
    }

    fn maximum_lockup(&self) -> u64 {
        let mut assets = Array::<u64>::new();
        assets.push(self.votingAsset.value().0);
        let settings: Array<SettingsCheck> =
            AbiCall::new(self.staking.value(), STAKING_GET_SETTINGS)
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
        avm_sdk::logged_assert!(
            result.participation == 0,
            "errGset"
        );
        if self.minimumApprovals.value() > result.minimumApprovals {
            result.minimumApprovals = self.minimumApprovals.value();
        }
        result
    }

    fn validate_configuration(&self) {
        avm_sdk::logged_assert!(
            self.eligible_locked_power() > 0,
            "errGsnp"
        );
        avm_sdk::logged_assert!(
            self.maximum_lockup() > ONE_WEEK,
            "errGstk"
        );
        avm_sdk::logged_assert!(
            self.minimumApprovals.value() > 0,
            "errGset"
        );
        self.validate_guild_settings();
    }

    fn configure_locked_token(&self, staking: AppId, asset: AssetId, minimumApprovals: u64) {
        avm_sdk::logged_assert!(staking.0 > 0, "errGstk");
        avm_sdk::logged_assert!(
            asset.0 > 0 && asset.total() > 0,
            "errGast"
        );
        avm_sdk::logged_assert!(
            asset.decimals() <= MAX_LOCKED_TOKEN_DECIMALS,
            "errGast"
        );
        avm_sdk::logged_assert!(
            minimumApprovals > 0,
            "errGset"
        );
        self.staking.set(staking);
        self.votingAsset.set(asset);
        self.votingUnit.set(ops::exp(10, asset.decimals()));
        self.minimumApprovals.set(minimumApprovals);
    }

    fn validate_consensus_action(&self, data: Bytes) -> u64 {
        let code = consensus_action_code(data);
        if code == LOCKED_TOKEN_ACTION_SET_MINIMUM_APPROVALS {
            let action = <ConsensusActionSetMinimumApprovals as Arc4Codec>::arc4_decode(
                consensus_action_payload(data),
            );
            avm_sdk::logged_assert!(
                action.minimumApprovals > 0,
                "errGset"
            );
            return 0;
        }
        avm_sdk::logged_err!("errGcac");
    }

    fn demonstrated_approvals(&self, proposalID: u64) -> u64 {
        demonstrated_approvals_impl(self.activated.value(), self.ballots, proposalID)
    }

    fn proposal_voting_end(&self, proposalID: u64) -> u64 {
        self.require_guild();
        avm_sdk::logged_assert!(
            self.ballots.exists(proposalID),
            "errGprp"
        );
        self.ballots.get(proposalID).votingEnd
    }

    fn vote_with_power(
        &self,
        mbrPayment: PaymentTransaction,
        voter: Address,
        proposalID: u64,
        vote: arc4::UInt8,
        power: u64,
    ) {
        self.require_guild();
        record_vote_impl(
            self.guild.value(),
            self.ballots,
            self.votes,
            mbrPayment,
            voter,
            proposalID,
            vote,
            power,
        );
    }

    fn bind_guild_impl(&self, guild: AppId) {
        avm_sdk::logged_assert!(
            global::caller_application_id().0 != 0
                && (global::caller_application_address() == global::creator_address()
                    || guild.creator() == global::caller_application_address()),
            "errGfac"
        );
        avm_sdk::logged_assert!(
            !self.guild.exists() && guild.0 > 0,
            "errGwst"
        );
        let (consensusID, exists) =
            intrinsics::app_global_get_ex_u64(guild.0, Bytes::from_slice(GS_KEY_GUILD_CONSENSUS));
        avm_sdk::logged_assert!(
            exists && consensusID == global::current_application_id().0,
            "errGprp"
        );
        self.guild.set(guild);
    }

    // READ ONLY METHODS ----------------------------------------------------------------------------

    #[avm_sdk::method(name = "validateSettings", readonly)]
    pub fn validate_settings(&self, settings: GuildProposalSettings) {
        validate_settings_base(settings);
        avm_sdk::logged_assert!(
            settings.participation == 0 && settings.duration < self.maximum_lockup(),
            "errGset"
        );
    }

    // CONSENSUS METHODS ----------------------------------------------------------------------------

    #[avm_sdk::method(name = "validateActivation")]
    pub fn validate_activation(&self) {
        self.require_guild();
        self.validate_configuration();
        self.activated.set(true);
    }

    #[avm_sdk::method(name = "openProposal")]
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
            self.guild.value(),
            self.ballots,
            mbrPayment,
            proposalID,
            votingEnd,
            proposalRequirements,
            0,
            self.ballot_mbr(),
        );
        self.activeBallots.set(self.activeBallots.value() + 1);
    }

    #[avm_sdk::method(name = "resolveProposal")]
    pub fn resolve_proposal(&self, proposalID: u64) -> GuildConsensusResult {
        self.require_guild();
        let result = resolve_ballot_impl(self.ballots, proposalID);
        self.activeBallots.set(self.activeBallots.value() - 1);
        result
    }

    #[avm_sdk::method(name = "vote")]
    pub fn vote(
        &self,
        mbrPayment: PaymentTransaction,
        voter: Address,
        proposalID: u64,
        vote: arc4::UInt8,
        evidence: Bytes,
    ) {
        let _ = evidence;
        let votingEnd = self.proposal_voting_end(proposalID);
        self.vote_with_power(
            mbrPayment,
            voter,
            proposalID,
            vote,
            self.locked_power(voter, votingEnd),
        );
    }

    #[avm_sdk::method(name = "proposalPower", readonly)]
    pub fn proposal_power(&self, account: Address, evidence: Bytes, requiredThrough: u64) -> u64 {
        let _ = evidence;
        self.locked_power(account, requiredThrough)
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------------

    #[avm_sdk::method(name = "create", create = "require")]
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

    #[avm_sdk::method(name = "configurationMbr", readonly)]
    pub fn configuration_mbr(&self, config: Bytes) -> u64 {
        config.len() * 0
    }

    #[avm_sdk::method(name = "configure")]
    pub fn configure(&self, mbrPayment: PaymentTransaction, config: Bytes) {
        self.require_guild();
        avm_sdk::logged_assert!(
            payment_matches(
                mbrPayment,
                self.guild.value().address(),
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

    #[avm_sdk::method(name = "consensusActionMbr", readonly)]
    pub fn consensus_action_mbr(&self, data: Bytes) -> u64 {
        self.validate_consensus_action(data)
    }

    #[avm_sdk::method(name = "applyConsensusAction")]
    pub fn apply_consensus_action(&self, mbrPayment: PaymentTransaction, proposalID: u64, data: Bytes) {
        self.require_guild();
        let amount = self.validate_consensus_action(data);
        avm_sdk::logged_assert!(
            payment_matches(
                mbrPayment,
                self.guild.value().address(),
                global::current_application_address(),
                amount,
            ),
            "errGpay"
        );
        let minimumApprovals = <ConsensusActionSetMinimumApprovals as Arc4Codec>::arc4_decode(
            consensus_action_payload(data),
        )
        .minimumApprovals;
        avm_sdk::logged_assert!(
            minimumApprovals <= self.demonstrated_approvals(proposalID),
            "errGlko"
        );
        self.minimumApprovals.set(minimumApprovals);
    }

    // BASE ABI METHODS -----------------------------------------------------------------------------

    #[avm_sdk::method(name = "bindGuild")]
    pub fn bind_guild(&self, guild: AppId) {
        self.bind_guild_impl(guild);
    }

    #[avm_sdk::method(name = "cleanupBallot")]
    pub fn cleanup_ballot(&self, proposalID: u64, voters: Array<Address>) -> u64 {
        self.require_guild();
        cleanup_ballot_impl(
            self.guild.value(),
            self.ballots,
            self.votes,
            proposalID,
            voters,
        )
    }

    #[avm_sdk::method(name = "getBallot", readonly)]
    pub fn get_ballot(&self, proposalID: u64) -> GuildConsensusBallot {
        avm_sdk::logged_assert!(
            self.ballots.exists(proposalID),
            "errGprp"
        );
        self.ballots.get(proposalID)
    }

    #[avm_sdk::method(name = "voteMbr", readonly)]
    pub fn vote_mbr(&self) -> u64 {
        GUILD_VOTE_MBR
    }

    #[avm_sdk::method(name = "hasVoted", readonly)]
    pub fn has_voted(&self, proposalID: u64, voter: Address) -> bool {
        self.votes.exists(GuildVoteKey { proposalID, voter })
    }

    #[avm_sdk::method(name = "ballotMbr", readonly)]
    pub fn ballot_mbr(&self) -> u64 {
        GUILD_CONSENSUS_BALLOT_MBR
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}
}
