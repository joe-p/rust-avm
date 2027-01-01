//! Port of Akita's `FixedSignerGuildConsensus`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/guilds/consensus/fixed-signers/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiPayment};
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address,
    AppId,
    Arc4Codec,
    Array,
    Box,
    BoxMap,
    Bytes,
    GlobalState,
    String,
    TxnType,
    global,
    intrinsics,
    itxn,
    tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Object75E64AB9 {
    pub weight: u64,
    pub since: u64,
    pub slot: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ObjectA760343E {
    pub account: Address,
    pub since: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ObjectA68503ED {
    pub weight: u64,
    pub until: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ObjectEEB10897 {
    pub epoch: u64,
    pub mode: arc4::UInt8,
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
#[allow(non_snake_case)]
fn ARC58_REKEY_TO_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_rekey_to_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
fn ARC58_VERIFY_AUTH_ADDRESS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_verify_auth_address)
}

#[puya_sdk::contract(
    name = "FixedSignerGuildConsensus",
    avm_version = 13,
    state_totals(global_bytes = 8, global_uints = 12)
)]
pub struct FixedSignerGuildConsensus {
    // GLOBAL STATE
    #[state(key = "signer_threshold")]
    threshold: GlobalState<u64>,
    #[state(name = "memberCount")]
    member_count: GlobalState<u64>,
    #[state(key = "member_power", name = "eligiblePower")]
    eligible_power: GlobalState<u64>,
    #[state(key = "members_locked", name = "membershipLocked")]
    membership_locked: GlobalState<bool>,
    #[state(name = "weightMode")]
    weight_mode: GlobalState<arc4::UInt8>,
    #[state(name = "membershipEpoch")]
    membership_epoch: GlobalState<u64>,
    #[state(name = "maximumMemberWeight")]
    maximum_member_weight: GlobalState<u64>,

    // BOXES
    #[state(key_prefix = "m")]
    members: BoxMap<Address, Object75E64AB9>,
    #[state(key_prefix = "h", name = "memberHistory")]
    member_history: BoxMap<ObjectA760343E, ObjectA68503ED>,
    #[state(key_prefix = "s", name = "memberSnapshots")]
    member_snapshots: BoxMap<u64, ObjectEEB10897>,
    #[state(key = "w", name = "memberWeights")]
    member_weights: Box<Bytes>,
}

impl GuildConsensusState for FixedSignerGuildConsensus {}

#[puya_sdk::contract(
    name = "FixedSignerGuildConsensus",
)]
impl FixedSignerGuildConsensus {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.active_ballots().set(0);
        self.activated().set(false);
        self.member_count.set(0);
        self.eligible_power.set(0);
        self.membership_locked.set(false);
        self.membership_epoch.set(0);
        self.maximum_member_weight.set(0);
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

    fn require_membership_mutable(&self) {
        puya_sdk::logged_assert!(
            !self.membership_locked.value(),
            "errGmlk"
        );
    }

    fn weight_mode_value(&self) -> arc4::UInt8 {
        let (raw, exists) =
            intrinsics::app_global_get_ex_bytes(0, self.weight_mode.key());
        puya_sdk::assert(exists);
        arc4::UInt8::from_bytes_unchecked(raw)
    }

    fn create_member(&self, account: Address, weight: u64) {
        puya_sdk::logged_assert!(account != global::zero_address(), "errGmem");
        puya_sdk::logged_assert!(weight > 0, "errGwgt");
        puya_sdk::logged_assert!(!self.members.exists(account), "errGmex");
        let member_count = self.member_count.value();
        let mut slot = 0u64;
        if !self.member_weights.exists() {
            let _ = self.member_weights.create(8);
        } else {
            let size = self.member_weights.length();
            let slots = size / 8;
            slot = slots;
            if member_count < slots {
                slot = 0;
                while slot < slots
                    && intrinsics::btoi(self.member_weights.extract(slot * 8, 8)) != 0
                {
                    puya_sdk::ensure_budget(300);
                    slot += 1;
                }
            }
            if slot == slots {
                self.member_weights.resize(size + 8);
            }
        }
        self.member_weights.replace(slot * 8, intrinsics::itob(weight));
        let epoch = self.membership_epoch.value() + 1;
        self.membership_epoch.set(epoch);
        self.members.set(
            account,
            Object75E64AB9 {
                weight,
                since: epoch,
                slot,
            },
        );
        if weight > self.maximum_member_weight.value() {
            self.maximum_member_weight.set(weight);
        }
        self.member_count.set(member_count + 1);
        self.eligible_power.set(self.eligible_power.value() + weight);
    }

    fn validate_member_batch(&self, mode: arc4::UInt8, members: Array<FixedSignerMember>) {
        let mode_code = mode.as_u64();
        puya_sdk::logged_assert!(
            mode_code == WEIGHT_MODE_EQUAL || mode_code == WEIGHT_MODE_ASSIGNED,
            "errGwgt"
        );
        let len = members.len();
        puya_sdk::logged_assert!(len > 0, "errGmem");
        puya_sdk::logged_assert!(
            self.member_count.value() + len <= MAX_FIXED_SIGNER_MEMBERS,
            "errGmlm"
        );
        if self.member_count.value() > 0 {
            puya_sdk::logged_assert!(
                self.weight_mode_value() == mode,
                "errGtyp"
            );
        }
        let mut i = 0u64;
        while i < len {
            let member = members.get(i);
            puya_sdk::logged_assert!(
                member.account != global::zero_address(),
                "errGmem"
            );
            puya_sdk::logged_assert!(member.weight > 0, "errGwgt");
            if mode_code == WEIGHT_MODE_EQUAL {
                puya_sdk::logged_assert!(member.weight == 1, "errGwgt");
            }
            puya_sdk::logged_assert!(
                !self.members.exists(member.account),
                "errGmex"
            );
            let mut j = 0u64;
            while j < i {
                puya_sdk::logged_assert!(
                    member.account != members.get(j).account,
                    "errGmex"
                );
                j += 1;
            }
            i += 1;
        }
    }

    fn validate_member_removal(&self, member: Address) {
        puya_sdk::logged_assert!(self.members.exists(member), "errGmmi");
        let remainingCount = self.member_count.value() - 1;
        let remainingAssignedPower = self.eligible_power.value() - self.members.get(member).weight;
        puya_sdk::logged_assert!(remainingCount > 0, "errGthr");
        let mode = self.weight_mode_value().as_u64();
        if mode == WEIGHT_MODE_EQUAL {
            puya_sdk::logged_assert!(
                remainingCount >= self.threshold.value(),
                "errGthr"
            );
        } else if mode == WEIGHT_MODE_ASSIGNED {
            puya_sdk::logged_assert!(
                remainingAssignedPower >= self.threshold.value(),
                "errGthr"
            );
        }
    }

    fn validate_member_weight(&self, member: Address, weight: u64) {
        puya_sdk::logged_assert!(
            self.weight_mode_value().as_u64() == WEIGHT_MODE_ASSIGNED && weight > 0,
            "errGwgt"
        );
        puya_sdk::logged_assert!(self.members.exists(member), "errGmmi");
        let eligiblePower =
            self.eligible_power.value() - self.members.get(member).weight + weight;
        puya_sdk::logged_assert!(
            eligiblePower >= self.threshold.value(),
            "errGthr"
        );
    }

    fn validate_threshold(&self, threshold: u64) {
        puya_sdk::logged_assert!(
            threshold > 0
                && (self.member_count.value() == 0 || threshold <= self.total_member_power()),
            "errGthr"
        );
    }

    fn validate_weight_mode(&self, mode: arc4::UInt8) {
        let m = mode.as_u64();
        puya_sdk::logged_assert!(
            m == WEIGHT_MODE_EQUAL || m == WEIGHT_MODE_ASSIGNED,
            "errGwgt"
        );
        let member_count = self.member_count.value();
        if member_count == 0 {
            return;
        }
        let power = if m == WEIGHT_MODE_EQUAL {
            member_count
        } else {
            self.eligible_power.value()
        };
        puya_sdk::logged_assert!(
            self.threshold.value() <= power,
            "errGthr"
        );
    }

    fn member_power(&self, account: Address) -> u64 {
        if !self.members.exists(account) {
            return 0;
        }
        let mode = self.weight_mode_value().as_u64();
        if mode == WEIGHT_MODE_EQUAL {
            return 1;
        }
        if mode == WEIGHT_MODE_ASSIGNED {
            return self.members.get(account).weight;
        }
        0
    }

    fn total_member_power(&self) -> u64 {
        let mode = self.weight_mode_value().as_u64();
        if mode == WEIGHT_MODE_EQUAL {
            return self.member_count.value();
        }
        if mode == WEIGHT_MODE_ASSIGNED {
            return self.eligible_power.value();
        }
        0
    }

    fn requirements_for_proposal(
        &self,
        requirements: GuildConsensusRequirements,
    ) -> GuildConsensusRequirements {
        let mut result = requirements;
        let threshold = self.threshold.value();
        if threshold > result.minimumApprovals {
            result.minimumApprovals = threshold;
        }
        result
    }

    fn validate_configuration(&self) {
        let eligible_power = self.total_member_power();
        let threshold = self.threshold.value();
        puya_sdk::logged_assert!(
            self.member_count.value() > 0
                && threshold > 0
                && threshold <= eligible_power,
            "errGthr"
        );
    }

    fn checkpoint_member(&self, account: Address) {
        let member = self.members.get(account);
        let epoch = self.membership_epoch.value() + 1;
        self.membership_epoch.set(epoch);
        self.member_history.set(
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
        let size = self.member_weights.length();
        let mut offset = 0u64;
        while offset < size {
            puya_sdk::ensure_budget(300);
            let weight = intrinsics::btoi(self.member_weights.extract(offset, 8));
            if weight > maximum {
                maximum = weight;
            }
            offset += 8;
        }
        self.maximum_member_weight.set(maximum);
    }

    fn snapshot_power(&self, account: Address, proposalID: u64, evidence: Bytes) -> u64 {
        puya_sdk::logged_assert!(
            self.member_snapshots.exists(proposalID),
            "errGmem"
        );
        let snapshot = self.member_snapshots.get(proposalID);
        let mut weight = 0u64;
        if self.members.exists(account) && self.members.get(account).since <= snapshot.epoch {
            weight = self.members.get(account).weight;
        } else if evidence.len() == 8 {
            let since = intrinsics::btoi(evidence);
            let key = ObjectA760343E { account, since };
            if since <= snapshot.epoch && self.member_history.exists(key) {
                let checkpoint = self.member_history.get(key);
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
        puya_sdk::logged_assert!(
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
            puya_sdk::logged_assert!(member != global::zero_address(), "errGmem");
            self.validate_member_removal(member);
            return 0;
        }
        if code == FIXED_SIGNER_ACTION_SET_MEMBER_WEIGHT {
            let action =
                <FixedSignerActionSetMemberWeight as Arc4Codec>::arc4_decode(payload);
            puya_sdk::logged_assert!(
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
        puya_sdk::logged_err!("errGcac");
    }

    fn configure_members(
        &self,
        mbrPayment: PaymentTransaction,
        mode: arc4::UInt8,
        members: Array<FixedSignerMember>,
    ) {
        self.validate_member_batch(mode, members);
        if self.member_count.value() == 0 {
            self.weight_mode.set(mode);
        }
        puya_sdk::logged_assert!(
            payment_matches(
                mbrPayment,
                self.guild().value().address(),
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
            AbiPayment::new(self.guild().value().address(), refund).submit();
        }
    }

    fn remove_member(&self, member: Address) {
        self.validate_member_removal(member);
        let remainingCount = self.member_count.value() - 1;
        let member_state = self.members.get(member);
        let remainingAssignedPower = self.eligible_power.value() - member_state.weight;
        let slot = member_state.slot;
        self.checkpoint_member(member);
        self.member_weights
            .replace(slot * 8, intrinsics::itob(0));
        self.eligible_power.set(remainingAssignedPower);
        let _ = self.members.delete(member);
        self.member_count.set(remainingCount);
        self.recalculate_maximum_weight();
        if self.activated().value() {
            self.validate_guild_settings();
        }
    }

    fn set_member_weight(&self, member: Address, weight: u64) {
        self.validate_member_weight(member, weight);
        let old = self.members.get(member);
        let eligiblePower = self.eligible_power.value() - old.weight + weight;
        self.checkpoint_member(member);
        self.eligible_power.set(eligiblePower);
        let epoch = self.membership_epoch.value();
        self.members.set(
            member,
            Object75E64AB9 {
                weight,
                since: epoch,
                slot: old.slot,
            },
        );
        self.member_weights
            .replace(old.slot * 8, intrinsics::itob(weight));
        self.recalculate_maximum_weight();
        if self.activated().value() {
            self.validate_guild_settings();
        }
    }

    fn set_threshold(&self, threshold: u64, proposalID: u64) {
        self.validate_threshold(threshold);
        puya_sdk::logged_assert!(
            threshold <= self.threshold.value()
                || threshold <= self.demonstrated_approvals(proposalID),
            "errGlko"
        );
        self.threshold.set(threshold);
    }

    fn set_weight_mode(&self, mode: arc4::UInt8) {
        self.validate_weight_mode(mode);
        self.weight_mode.set(mode);
        if self.activated().value() {
            self.validate_guild_settings();
        }
    }

    fn lock_membership(&self) {
        self.validate_configuration();
        self.membership_locked.set(true);
    }

    // READ ONLY METHODS ----------------------------------------------------------------------------

    #[puya_sdk::method(name = "memberAdditionMbr", readonly)]
    pub fn member_addition_mbr(&self, count: u64) -> u64 {
        (FIXED_SIGNER_MEMBER_MBR + FIXED_SIGNER_WEIGHT_SLOT_MBR) * count
            + (if self.member_weights.exists() {
                0
            } else {
                FIXED_SIGNER_WEIGHTS_BOX_MBR
            })
    }

    #[puya_sdk::method(name = "historyMbr", readonly)]
    pub fn history_mbr(&self) -> u64 {
        FIXED_SIGNER_HISTORY_MBR
    }

    #[puya_sdk::method(name = "validateSettings", readonly)]
    pub fn validate_settings(&self, settings: GuildProposalSettings) {
        validate_settings_base(settings);
        if self.member_count.value() > 0 {
            let maximum = if self.weight_mode_value().as_u64() == WEIGHT_MODE_EQUAL {
                1
            } else {
                self.maximum_member_weight.value()
            };
            puya_sdk::logged_assert!(
                settings.power <= maximum
                    && settings.minimumApprovals <= self.total_member_power(),
                "errGset"
            );
        }
    }

    #[puya_sdk::method(name = "ballotMbr", readonly)]
    pub fn ballot_mbr(&self) -> u64 {
        GUILD_CONSENSUS_BALLOT_MBR + FIXED_SIGNER_SNAPSHOT_MBR
    }

    #[puya_sdk::method(name = "memberPowerAt", readonly)]
    pub fn member_power_at(&self, account: Address, proposalID: u64, evidence: Bytes) -> u64 {
        self.snapshot_power(account, proposalID, evidence)
    }

    #[puya_sdk::method(name = "cleanupBallot")]
    pub fn cleanup_ballot(&self, proposalID: u64, voters: Array<Address>) -> u64 {
        self.require_guild();
        let remaining = cleanup_ballot_impl(
            self.guild().value(),
            self.ballots(),
            self.votes(),
            proposalID,
            voters,
        );
        if remaining == 0 {
            let _ = self.member_snapshots.delete(proposalID);
            AbiPayment::new(self.guild().value().address(), FIXED_SIGNER_SNAPSHOT_MBR).submit();
        }
        remaining
    }

    // CONSENSUS METHODS ----------------------------------------------------------------------------

    #[puya_sdk::method(name = "validateActivation")]
    pub fn validate_activation(&self) {
        self.require_guild();
        self.validate_configuration();
        self.validate_guild_settings();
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
            self.total_member_power(),
            self.ballot_mbr(),
        );
        self.member_snapshots.set(
            proposalID,
            ObjectEEB10897 {
                epoch: self.membership_epoch.value(),
                mode: self.weight_mode_value(),
            },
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
        self.vote_with_power(
            mbrPayment,
            voter,
            proposalID,
            vote,
            self.snapshot_power(voter, proposalID, evidence),
        );
    }

    #[puya_sdk::method(name = "proposalPower", readonly)]
    pub fn proposal_power(&self, account: Address, evidence: Bytes, requiredThrough: u64) -> u64 {
        let _ = evidence;
        let _ = requiredThrough;
        self.member_power(account)
    }

    #[puya_sdk::method(name = "usePlugin")]
    pub fn use_plugin(
        &self,
        plugin: u64,
        escrow: String,
        methodOffsets: Array<u64>,
        fundsRequest: Array<(u64, u64)>,
        calls: Array<Array<Bytes>>,
    ) {
        puya_sdk::logged_assert!(self.activated().value(), "errGact");
        puya_sdk::logged_assert!(
            self.member_power(tx::sender()) >= self.threshold.value(),
            "errGpwr"
        );
        let (walletID, hasWallet) = intrinsics::app_global_get_ex_u64(
            self.guild().value().0,
            Bytes::from_slice(GS_KEY_GUILD_WALLET),
        );
        puya_sdk::logged_assert!(hasWallet, "errGwlr");
        let uses = calls;
        puya_sdk::logged_assert!(uses.len() > 0, "errGacn");

        let wallet = AppId(walletID);
        let balanceBefore = global::current_application_address().balance();
        itxn::begin();
        itxn::field_application_id(wallet);
        itxn::field_application_args(ARC58_REKEY_TO_PLUGIN());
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
        itxn::field_application_args(ARC58_VERIFY_AUTH_ADDRESS());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();

        let balanceAfter = global::current_application_address().balance();
        if balanceAfter > balanceBefore {
            AbiPayment::new(self.guild().value().address(), balanceAfter - balanceBefore).submit();
        }
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, governanceConfig: Bytes) {
        let config =
            <FixedSignerConsensusConfig as Arc4Codec>::arc4_decode(governanceConfig);
        puya_sdk::logged_assert!(
            config.threshold > 0,
            "errGthr"
        );
        self.initialize_consensus();
        self.threshold.set(config.threshold);
        self.weight_mode
            .set(arc4::UInt8::from_u64(WEIGHT_MODE_EQUAL));
    }

    // DRAFT CONFIGURATION --------------------------------------------------------------------------

    #[puya_sdk::method(name = "configurationMbr", readonly)]
    pub fn configuration_mbr(&self, config: Bytes) -> u64 {
        let configuration =
            <FixedSignerConsensusConfiguration as Arc4Codec>::arc4_decode(config);
        self.member_addition_mbr(configuration.members.len())
    }

    #[puya_sdk::method(name = "configure")]
    pub fn configure(&self, mbrPayment: PaymentTransaction, config: Bytes) {
        self.require_guild();
        self.require_membership_mutable();
        let configuration =
            <FixedSignerConsensusConfiguration as Arc4Codec>::arc4_decode(config);
        self.configure_members(mbrPayment, configuration.mode, configuration.members);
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
        let code = consensus_action_code(data);
        let payload = consensus_action_payload(data);
        if code == FIXED_SIGNER_ACTION_ADD_MEMBERS {
            let action = arc4::decode_unchecked::<FixedSignerActionAddMembers>(payload);
            self.configure_members(mbrPayment, action.mode, action.members);
        } else if code == FIXED_SIGNER_ACTION_REMOVE_MEMBER {
            let member = arc4::decode_unchecked::<FixedSignerActionRemoveMember>(payload).member;
            self.remove_member(member);
        } else if code == FIXED_SIGNER_ACTION_SET_MEMBER_WEIGHT {
            let action = arc4::decode_unchecked::<FixedSignerActionSetMemberWeight>(payload);
            self.set_member_weight(action.member, action.weight);
        } else if code == FIXED_SIGNER_ACTION_SET_THRESHOLD {
            let threshold =
                arc4::decode_unchecked::<FixedSignerActionSetThreshold>(payload).threshold;
            self.set_threshold(threshold, proposalID);
        } else if code == FIXED_SIGNER_ACTION_SET_WEIGHT_MODE {
            let mode = arc4::decode_unchecked::<FixedSignerActionSetWeightMode>(payload).mode;
            self.set_weight_mode(mode);
        } else if code == FIXED_SIGNER_ACTION_LOCK_MEMBERSHIP {
            self.lock_membership();
        } else {
            puya_sdk::logged_err!("errGcac");
        }
    }

    // BASE ABI METHODS -----------------------------------------------------------------------------

}

impl GuildConsensusBase for FixedSignerGuildConsensus {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
    #[puya_sdk::method(name = "arc58_rekeyToPlugin")]
    fn arc58_rekey_to_plugin(&self, arg0: u64, arg1: u64, arg2: puya_sdk::String, arg3: puya_sdk::DynamicArray<u64>, arg4: puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "arc58_verifyAuthAddress")]
    fn arc58_verify_auth_address(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct Arc58AbiMarker;
impl Arc58Abi for Arc58AbiMarker {}

