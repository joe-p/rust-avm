//! Port of Akita's `FixedSignerGuildConsensus`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/guilds/consensus/fixed-signers/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiPayment};
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, Arc4Codec, Array, Box, BoxMap, Bytes, GlobalState, String, TxnType, global,
    intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Object75E64AB9 {
    pub weight: u64,
    pub since: u64,
    pub slot: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ObjectA760343E {
    pub account: Address,
    pub since: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ObjectA68503ED {
    pub weight: u64,
    pub until: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ObjectEEB10897 {
    pub epoch: u64,
    pub mode: arc4::UInt8,
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const ARC58_REKEY_TO_PLUGIN: &[u8; 4] =
    avm_sdk::selector!("arc58_rekeyToPlugin(uint64,uint64,string,uint64[],(uint64,uint64)[])void");
const ARC58_VERIFY_AUTH_ADDRESS: &[u8; 4] = avm_sdk::selector!("arc58_verifyAuthAddress()void");

#[avm_sdk::contract(
    name = "FixedSignerGuildConsensus",
    avm_version = 13,
    state_totals(global_bytes = 8, global_uints = 12, local_bytes = 0, local_uints = 0)
)]
pub struct FixedSignerGuildConsensus {
    // GLOBAL STATE
    #[state(key = "guild")]
    guild: GlobalState<AppId>,
    #[state(key = "active_ballots")]
    activeBallots: GlobalState<u64>,
    #[state(key = "activated")]
    activated: GlobalState<bool>,
    #[state(key = "signer_threshold")]
    threshold: GlobalState<u64>,
    #[state(key = "member_count")]
    memberCount: GlobalState<u64>,
    #[state(key = "member_power")]
    eligiblePower: GlobalState<u64>,
    #[state(key = "members_locked")]
    membershipLocked: GlobalState<bool>,
    #[state(key = "weight_mode")]
    weightMode: GlobalState<arc4::UInt8>,
    #[state(key = "membership_epoch")]
    membershipEpoch: GlobalState<u64>,
    #[state(key = "maximum_member_weight")]
    maximumMemberWeight: GlobalState<u64>,

    // BOXES
    #[state(key_prefix = "b")]
    ballots: BoxMap<u64, GuildConsensusBallot>,
    #[state(key_prefix = "v")]
    votes: BoxMap<GuildVoteKey, GuildVote>,
    #[state(key_prefix = "m")]
    members: BoxMap<Address, Object75E64AB9>,
    #[state(key_prefix = "h")]
    memberHistory: BoxMap<ObjectA760343E, ObjectA68503ED>,
    #[state(key_prefix = "s")]
    memberSnapshots: BoxMap<u64, ObjectEEB10897>,
    #[state(key = "w")]
    memberWeights: Box<Bytes>,
}

#[avm_sdk::contract(name = "FixedSignerGuildConsensus")]
impl FixedSignerGuildConsensus {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.activeBallots.set(0);
        self.activated.set(false);
        self.memberCount.set(0);
        self.eligiblePower.set(0);
        self.membershipLocked.set(false);
        self.membershipEpoch.set(0);
        self.maximumMemberWeight.set(0);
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

    fn require_membership_mutable(&self) {
        avm_sdk::logged_assert!(
            !self.membershipLocked.value(),
            "errGmlk"
        );
    }

    fn power_for_mode(&self, mode: arc4::UInt8) -> u64 {
        let m = mode.as_u64();
        if m == WEIGHT_MODE_EQUAL {
            return self.memberCount.value();
        }
        if m == WEIGHT_MODE_ASSIGNED {
            return self.eligiblePower.value();
        }
        0
    }

    fn create_member(&self, account: Address, weight: u64) {
        avm_sdk::logged_assert!(account != global::zero_address(), "errGmem");
        avm_sdk::logged_assert!(weight > 0, "errGwgt");
        avm_sdk::logged_assert!(!self.members.exists(account), "errGmex");
        let mut slot = 0u64;
        if !self.memberWeights.exists() {
            let _ = self.memberWeights.create(8);
        } else {
            let size = self.memberWeights.length();
            let slots = size / 8;
            slot = slots;
            if self.memberCount.value() < slots {
                slot = 0;
                while slot < slots
                    && intrinsics::btoi(self.memberWeights.extract(slot * 8, 8)) != 0
                {
                    avm_sdk::ensure_budget(300);
                    slot += 1;
                }
            }
            if slot == slots {
                self.memberWeights.resize(size + 8);
            }
        }
        self.memberWeights.replace(slot * 8, intrinsics::itob(weight));
        let epoch = self.membershipEpoch.value() + 1;
        self.membershipEpoch.set(epoch);
        self.members.set(
            account,
            Object75E64AB9 {
                weight,
                since: epoch,
                slot,
            },
        );
        if weight > self.maximumMemberWeight.value() {
            self.maximumMemberWeight.set(weight);
        }
        self.memberCount.set(self.memberCount.value() + 1);
        self.eligiblePower.set(self.eligiblePower.value() + weight);
    }

    fn validate_member_batch(&self, mode: arc4::UInt8, members: Array<FixedSignerMember>) {
        let mode_code = mode.as_u64();
        avm_sdk::logged_assert!(
            mode_code == WEIGHT_MODE_EQUAL || mode_code == WEIGHT_MODE_ASSIGNED,
            "errGwgt"
        );
        let len = members.len();
        avm_sdk::logged_assert!(len > 0, "errGmem");
        avm_sdk::logged_assert!(
            self.memberCount.value() + len <= MAX_FIXED_SIGNER_MEMBERS,
            "errGmlm"
        );
        if self.memberCount.value() > 0 {
            avm_sdk::logged_assert!(
                self.weightMode.value() == mode,
                "errGtyp"
            );
        }
        let mut i = 0u64;
        while i < len {
            let member = members.get(i);
            avm_sdk::logged_assert!(
                member.account != global::zero_address(),
                "errGmem"
            );
            avm_sdk::logged_assert!(member.weight > 0, "errGwgt");
            if mode_code == WEIGHT_MODE_EQUAL {
                avm_sdk::logged_assert!(member.weight == 1, "errGwgt");
            }
            avm_sdk::logged_assert!(
                !self.members.exists(member.account),
                "errGmex"
            );
            let mut j = 0u64;
            while j < i {
                avm_sdk::logged_assert!(
                    member.account != members.get(j).account,
                    "errGmex"
                );
                j += 1;
            }
            i += 1;
        }
    }

    fn validate_member_removal(&self, member: Address) {
        avm_sdk::logged_assert!(self.members.exists(member), "errGmmi");
        let remainingCount = self.memberCount.value() - 1;
        let remainingAssignedPower = self.eligiblePower.value() - self.members.get(member).weight;
        avm_sdk::logged_assert!(remainingCount > 0, "errGthr");
        let mode = self.weightMode.value().as_u64();
        if mode == WEIGHT_MODE_EQUAL {
            avm_sdk::logged_assert!(
                remainingCount >= self.threshold.value(),
                "errGthr"
            );
        } else if mode == WEIGHT_MODE_ASSIGNED {
            avm_sdk::logged_assert!(
                remainingAssignedPower >= self.threshold.value(),
                "errGthr"
            );
        }
    }

    fn validate_member_weight(&self, member: Address, weight: u64) {
        avm_sdk::logged_assert!(
            self.weightMode.value().as_u64() == WEIGHT_MODE_ASSIGNED && weight > 0,
            "errGwgt"
        );
        avm_sdk::logged_assert!(self.members.exists(member), "errGmmi");
        let eligiblePower =
            self.eligiblePower.value() - self.members.get(member).weight + weight;
        avm_sdk::logged_assert!(
            eligiblePower >= self.threshold.value(),
            "errGthr"
        );
    }

    fn validate_threshold(&self, threshold: u64) {
        avm_sdk::logged_assert!(
            threshold > 0
                && (self.memberCount.value() == 0 || threshold <= self.total_member_power()),
            "errGthr"
        );
    }

    fn validate_weight_mode(&self, mode: arc4::UInt8) {
        let m = mode.as_u64();
        avm_sdk::logged_assert!(
            m == WEIGHT_MODE_EQUAL || m == WEIGHT_MODE_ASSIGNED,
            "errGwgt"
        );
        avm_sdk::logged_assert!(
            self.memberCount.value() == 0 || self.threshold.value() <= self.power_for_mode(mode),
            "errGthr"
        );
    }

    fn member_power(&self, account: Address) -> u64 {
        if !self.members.exists(account) {
            return 0;
        }
        let mode = self.weightMode.value().as_u64();
        if mode == WEIGHT_MODE_EQUAL {
            return 1;
        }
        if mode == WEIGHT_MODE_ASSIGNED {
            return self.members.get(account).weight;
        }
        0
    }

    fn total_member_power(&self) -> u64 {
        let mode = self.weightMode.value().as_u64();
        if mode == WEIGHT_MODE_EQUAL {
            return self.memberCount.value();
        }
        if mode == WEIGHT_MODE_ASSIGNED {
            return self.eligiblePower.value();
        }
        0
    }

    fn requirements_for_proposal(
        &self,
        requirements: GuildConsensusRequirements,
    ) -> GuildConsensusRequirements {
        let mut result = requirements;
        if self.threshold.value() > result.minimumApprovals {
            result.minimumApprovals = self.threshold.value();
        }
        result
    }

    fn validate_configuration(&self) {
        let eligible_power = self.total_member_power();
        avm_sdk::logged_assert!(
            self.memberCount.value() > 0
                && self.threshold.value() > 0
                && self.threshold.value() <= eligible_power,
            "errGthr"
        );
    }

    fn checkpoint_member(&self, account: Address) {
        let member = self.members.get(account);
        let epoch = self.membershipEpoch.value() + 1;
        self.membershipEpoch.set(epoch);
        self.memberHistory.set(
            ObjectA760343E {
                account,
                since: member.since,
            },
            ObjectA68503ED {
                weight: member.weight,
                until: epoch,
            },
        );
    }

    fn recalculate_maximum_weight(&self) {
        let mut maximum = 0u64;
        let size = self.memberWeights.length();
        let mut offset = 0u64;
        while offset < size {
            avm_sdk::ensure_budget(300);
            let weight = intrinsics::btoi(self.memberWeights.extract(offset, 8));
            if weight > maximum {
                maximum = weight;
            }
            offset += 8;
        }
        self.maximumMemberWeight.set(maximum);
    }

    fn snapshot_power(&self, account: Address, proposalID: u64, evidence: Bytes) -> u64 {
        avm_sdk::logged_assert!(
            self.memberSnapshots.exists(proposalID),
            "errGmem"
        );
        let snapshot = self.memberSnapshots.get(proposalID);
        let mut weight = 0u64;
        if self.members.exists(account) && self.members.get(account).since <= snapshot.epoch {
            weight = self.members.get(account).weight;
        } else if evidence.len() == 8 {
            let since = intrinsics::btoi(evidence);
            let key = ObjectA760343E { account, since };
            if since <= snapshot.epoch && self.memberHistory.exists(key) {
                let checkpoint = self.memberHistory.get(key);
                if snapshot.epoch < checkpoint.until {
                    weight = checkpoint.weight;
                }
            }
        }
        if weight == 0 {
            0
        } else if snapshot.mode.as_u64() == WEIGHT_MODE_EQUAL {
            1
        } else {
            weight
        }
    }

    fn validate_consensus_action(&self, data: Bytes) -> u64 {
        let code = consensus_action_code(data);
        let payload = consensus_action_payload(data);
        if code == FIXED_SIGNER_ACTION_LOCK_MEMBERSHIP {
            self.validate_configuration();
            return 0;
        }
        avm_sdk::logged_assert!(
            code >= FIXED_SIGNER_ACTION_ADD_MEMBERS
                && code <= FIXED_SIGNER_ACTION_SET_WEIGHT_MODE,
            "errGcac"
        );
        self.require_membership_mutable();
        if code == FIXED_SIGNER_ACTION_ADD_MEMBERS {
            let action =
                <FixedSignerActionAddMembers as Arc4Codec>::arc4_decode(payload);
            self.validate_member_batch(action.mode, action.members);
            return self.member_addition_mbr(action.members.len());
        }
        if code == FIXED_SIGNER_ACTION_REMOVE_MEMBER {
            let member =
                <FixedSignerActionRemoveMember as Arc4Codec>::arc4_decode(payload).member;
            avm_sdk::logged_assert!(member != global::zero_address(), "errGmem");
            self.validate_member_removal(member);
            return 0;
        }
        if code == FIXED_SIGNER_ACTION_SET_MEMBER_WEIGHT {
            let action =
                <FixedSignerActionSetMemberWeight as Arc4Codec>::arc4_decode(payload);
            avm_sdk::logged_assert!(
                action.member != global::zero_address(),
                "errGmem"
            );
            self.validate_member_weight(action.member, action.weight);
            return self.history_mbr();
        }
        if code == FIXED_SIGNER_ACTION_SET_THRESHOLD {
            let threshold =
                <FixedSignerActionSetThreshold as Arc4Codec>::arc4_decode(payload).threshold;
            self.validate_threshold(threshold);
            return 0;
        }
        if code == FIXED_SIGNER_ACTION_SET_WEIGHT_MODE {
            let mode =
                <FixedSignerActionSetWeightMode as Arc4Codec>::arc4_decode(payload).mode;
            self.validate_weight_mode(mode);
            return 0;
        }
        avm_sdk::logged_err!("errGcac");
    }

    fn configure_members(
        &self,
        mbrPayment: PaymentTransaction,
        mode: arc4::UInt8,
        members: Array<FixedSignerMember>,
    ) {
        self.validate_member_batch(mode, members);
        if self.memberCount.value() == 0 {
            self.weightMode.set(mode);
        }
        avm_sdk::logged_assert!(
            payment_matches(
                mbrPayment,
                self.guild.value().address(),
                global::current_application_address(),
                self.member_addition_mbr(members.len()),
            ),
            "errGpay"
        );
        let previousMbr = global::current_application_address().min_balance();
        let mut i = 0u64;
        while i < members.len() {
            let member = members.get(i);
            self.create_member(member.account, member.weight);
            i += 1;
        }
        let refund =
            mbrPayment.amount() - (global::current_application_address().min_balance() - previousMbr);
        if refund > 0 {
            AbiPayment::new(self.guild.value().address(), refund).submit();
        }
    }

    fn remove_member(&self, member: Address) {
        self.validate_member_removal(member);
        let remainingCount = self.memberCount.value() - 1;
        let member_state = self.members.get(member);
        let remainingAssignedPower = self.eligiblePower.value() - member_state.weight;
        let slot = member_state.slot;
        self.checkpoint_member(member);
        self.memberWeights
            .replace(slot * 8, intrinsics::itob(0));
        self.eligiblePower.set(remainingAssignedPower);
        let _ = self.members.delete(member);
        self.memberCount.set(remainingCount);
        self.recalculate_maximum_weight();
        if self.activated.value() {
            self.validate_guild_settings();
        }
    }

    fn set_member_weight(&self, member: Address, weight: u64) {
        self.validate_member_weight(member, weight);
        let old = self.members.get(member);
        let eligiblePower = self.eligiblePower.value() - old.weight + weight;
        self.checkpoint_member(member);
        self.eligiblePower.set(eligiblePower);
        let epoch = self.membershipEpoch.value();
        self.members.set(
            member,
            Object75E64AB9 {
                weight,
                since: epoch,
                slot: old.slot,
            },
        );
        self.memberWeights
            .replace(old.slot * 8, intrinsics::itob(weight));
        self.recalculate_maximum_weight();
        if self.activated.value() {
            self.validate_guild_settings();
        }
    }

    fn set_threshold(&self, threshold: u64, proposalID: u64) {
        self.validate_threshold(threshold);
        avm_sdk::logged_assert!(
            threshold <= self.threshold.value()
                || threshold <= self.demonstrated_approvals(proposalID),
            "errGlko"
        );
        self.threshold.set(threshold);
    }

    fn set_weight_mode(&self, mode: arc4::UInt8) {
        self.validate_weight_mode(mode);
        self.weightMode.set(mode);
        if self.activated.value() {
            self.validate_guild_settings();
        }
    }

    fn lock_membership(&self) {
        self.validate_configuration();
        self.membershipLocked.set(true);
    }

    fn demonstrated_approvals(&self, proposalID: u64) -> u64 {
        demonstrated_approvals_impl(self.activated.value(), self.ballots, proposalID)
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

    #[avm_sdk::method(name = "memberAdditionMbr", readonly)]
    pub fn member_addition_mbr(&self, count: u64) -> u64 {
        (FIXED_SIGNER_MEMBER_MBR + FIXED_SIGNER_WEIGHT_SLOT_MBR) * count
            + (if self.memberWeights.exists() {
                0
            } else {
                FIXED_SIGNER_WEIGHTS_BOX_MBR
            })
    }

    #[avm_sdk::method(name = "historyMbr", readonly)]
    pub fn history_mbr(&self) -> u64 {
        FIXED_SIGNER_HISTORY_MBR
    }

    #[avm_sdk::method(name = "validateSettings", readonly)]
    pub fn validate_settings(&self, settings: GuildProposalSettings) {
        validate_settings_base(settings);
        if self.memberCount.value() > 0 {
            let maximum = if self.weightMode.value().as_u64() == WEIGHT_MODE_EQUAL {
                1
            } else {
                self.maximumMemberWeight.value()
            };
            avm_sdk::logged_assert!(
                settings.power <= maximum
                    && settings.minimumApprovals <= self.total_member_power(),
                "errGset"
            );
        }
    }

    #[avm_sdk::method(name = "ballotMbr", readonly)]
    pub fn ballot_mbr(&self) -> u64 {
        GUILD_CONSENSUS_BALLOT_MBR + FIXED_SIGNER_SNAPSHOT_MBR
    }

    #[avm_sdk::method(name = "memberPowerAt", readonly)]
    pub fn member_power_at(&self, account: Address, proposalID: u64, evidence: Bytes) -> u64 {
        self.snapshot_power(account, proposalID, evidence)
    }

    #[avm_sdk::method(name = "cleanupBallot")]
    pub fn cleanup_ballot(&self, proposalID: u64, voters: Array<Address>) -> u64 {
        self.require_guild();
        let remaining = cleanup_ballot_impl(
            self.guild.value(),
            self.ballots,
            self.votes,
            proposalID,
            voters,
        );
        if remaining == 0 {
            let _ = self.memberSnapshots.delete(proposalID);
            AbiPayment::new(self.guild.value().address(), FIXED_SIGNER_SNAPSHOT_MBR).submit();
        }
        remaining
    }

    // CONSENSUS METHODS ----------------------------------------------------------------------------

    #[avm_sdk::method(name = "validateActivation")]
    pub fn validate_activation(&self) {
        self.require_guild();
        self.validate_configuration();
        self.validate_guild_settings();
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
            self.total_member_power(),
            self.ballot_mbr(),
        );
        self.memberSnapshots.set(
            proposalID,
            ObjectEEB10897 {
                epoch: self.membershipEpoch.value(),
                mode: self.weightMode.value(),
            },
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
        self.vote_with_power(
            mbrPayment,
            voter,
            proposalID,
            vote,
            self.snapshot_power(voter, proposalID, evidence),
        );
    }

    #[avm_sdk::method(name = "proposalPower", readonly)]
    pub fn proposal_power(&self, account: Address, evidence: Bytes, requiredThrough: u64) -> u64 {
        let _ = evidence;
        let _ = requiredThrough;
        self.member_power(account)
    }

    #[avm_sdk::method(name = "usePlugin")]
    pub fn use_plugin(
        &self,
        plugin: u64,
        escrow: String,
        methodOffsets: Array<u64>,
        fundsRequest: Array<(u64, u64)>,
        calls: Array<Array<Bytes>>,
    ) {
        avm_sdk::logged_assert!(self.activated.value(), "errGact");
        avm_sdk::logged_assert!(
            self.member_power(tx::sender()) >= self.threshold.value(),
            "errGpwr"
        );
        let (walletID, hasWallet) = intrinsics::app_global_get_ex_u64(
            self.guild.value().0,
            Bytes::from_slice(GS_KEY_GUILD_WALLET),
        );
        avm_sdk::logged_assert!(hasWallet, "errGwlr");
        let uses = calls;
        avm_sdk::logged_assert!(uses.len() > 0, "errGacn");

        let wallet = AppId(walletID);
        let balanceBefore = global::current_application_address().balance();
        itxn::begin();
        itxn::field_application_id(wallet);
        itxn::field_application_args(Bytes::from_slice(ARC58_REKEY_TO_PLUGIN));
        itxn::field_application_args(plugin.arc4_encode());
        itxn::field_application_args(0u64.arc4_encode());
        itxn::field_application_args(escrow.arc4_encode());
        itxn::field_application_args(methodOffsets.arc4_encode());
        itxn::field_application_args(fundsRequest.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);

        let mut i = 0u64;
        while i < uses.len() {
            let args = uses.get(i);
            itxn::next();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(AppId(plugin));
            itxn::field_fee(0);
            let mut j = 0u64;
            while j < args.len() {
                itxn::field_application_args(args.get(j));
                j += 1;
            }
            i += 1;
        }

        itxn::next();
        itxn::field_application_id(wallet);
        itxn::field_application_args(Bytes::from_slice(ARC58_VERIFY_AUTH_ADDRESS));
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();

        let balanceAfter = global::current_application_address().balance();
        if balanceAfter > balanceBefore {
            AbiPayment::new(self.guild.value().address(), balanceAfter - balanceBefore).submit();
        }
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------------

    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, governanceConfig: Bytes) {
        let config =
            <FixedSignerConsensusConfig as Arc4Codec>::arc4_decode(governanceConfig);
        avm_sdk::logged_assert!(
            config.threshold > 0,
            "errGthr"
        );
        self.initialize_consensus();
        self.threshold.set(config.threshold);
        self.weightMode
            .set(arc4::UInt8::from_u64(WEIGHT_MODE_EQUAL));
    }

    // DRAFT CONFIGURATION --------------------------------------------------------------------------

    #[avm_sdk::method(name = "configurationMbr", readonly)]
    pub fn configuration_mbr(&self, config: Bytes) -> u64 {
        let configuration =
            <FixedSignerConsensusConfiguration as Arc4Codec>::arc4_decode(config);
        self.member_addition_mbr(configuration.members.len())
    }

    #[avm_sdk::method(name = "configure")]
    pub fn configure(&self, mbrPayment: PaymentTransaction, config: Bytes) {
        self.require_guild();
        self.require_membership_mutable();
        let configuration =
            <FixedSignerConsensusConfiguration as Arc4Codec>::arc4_decode(config);
        self.configure_members(mbrPayment, configuration.mode, configuration.members);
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
        let code = consensus_action_code(data);
        let payload = consensus_action_payload(data);
        if code == FIXED_SIGNER_ACTION_ADD_MEMBERS {
            let action =
                <FixedSignerActionAddMembers as Arc4Codec>::arc4_decode(payload);
            self.configure_members(mbrPayment, action.mode, action.members);
        } else if code == FIXED_SIGNER_ACTION_REMOVE_MEMBER {
            let member =
                <FixedSignerActionRemoveMember as Arc4Codec>::arc4_decode(payload).member;
            self.remove_member(member);
        } else if code == FIXED_SIGNER_ACTION_SET_MEMBER_WEIGHT {
            let action =
                <FixedSignerActionSetMemberWeight as Arc4Codec>::arc4_decode(payload);
            self.set_member_weight(action.member, action.weight);
        } else if code == FIXED_SIGNER_ACTION_SET_THRESHOLD {
            let threshold =
                <FixedSignerActionSetThreshold as Arc4Codec>::arc4_decode(payload).threshold;
            self.set_threshold(threshold, proposalID);
        } else if code == FIXED_SIGNER_ACTION_SET_WEIGHT_MODE {
            let mode =
                <FixedSignerActionSetWeightMode as Arc4Codec>::arc4_decode(payload).mode;
            self.set_weight_mode(mode);
        } else if code == FIXED_SIGNER_ACTION_LOCK_MEMBERSHIP {
            self.lock_membership();
        } else {
            avm_sdk::logged_err!("errGcac");
        }
    }

    // BASE ABI METHODS -----------------------------------------------------------------------------

    #[avm_sdk::method(name = "bindGuild")]
    pub fn bind_guild(&self, guild: AppId) {
        self.bind_guild_impl(guild);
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

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}
}
