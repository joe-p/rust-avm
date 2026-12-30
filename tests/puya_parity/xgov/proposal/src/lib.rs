//! Port of xgov-beta-sc's `Proposal`
//! (`tests/references/xgov-beta-sc/smart_contracts/proposal/contract.py`).

#![no_std]

use avm_sdk::arc4::{self, AbiPayment};
use avm_sdk::gtxn::{PaymentTransaction, Transaction, TransactionBase};
use avm_sdk::{
    Address, AppId, Array, Box, BoxMap, Bytes, GlobalState, String, assert, global, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[inline(always)]
fn to_u8(v: u64) -> arc4::UInt8 {
    arc4::UInt8::from_u64(v)
}

#[inline(always)]
fn to_u32(v: u64) -> arc4::UInt32 {
    arc4::UInt32::from_u64(v)
}

#[avm_sdk::contract(
    name = "Proposal",
    key_type = "AVMBytes",
    state_totals(global_uints = 27, global_bytes = 3, local_uints = 0, local_bytes = 0)
)]
pub struct Proposal {
    // Base State
    #[state(key = "proposer")]
    proposer: GlobalState<Address>,
    #[state(key = "registry_app_id")]
    registry_app_id: GlobalState<u64>,

    // From xGov Registry
    #[state(key = "committee_id", value_type = "byte[32]")]
    committee_id: GlobalState<Bytes32>,
    #[state(key = "committee_members")]
    committee_members: GlobalState<u64>,
    #[state(key = "committee_votes")]
    committee_votes: GlobalState<u64>,
    #[state(key = "open_proposal_fee")]
    open_proposal_fee: GlobalState<u64>,
    #[state(key = "daemon_operation_funding_bps")]
    daemon_ops_funding_bps: GlobalState<u64>,

    // Time Anchors
    #[state(key = "open_timestamp")]
    open_ts: GlobalState<u64>,
    #[state(key = "submission_timestamp")]
    submission_ts: GlobalState<u64>,
    #[state(key = "vote_opening_timestamp")]
    vote_open_ts: GlobalState<u64>,

    // Proposal State
    #[state(key = "status")]
    status: GlobalState<u64>,
    #[state(key = "finalized")]
    finalized: GlobalState<bool>,
    #[state(key = "metadata_uploaded")]
    metadata_uploaded: GlobalState<bool>,

    // Proposal Configuration
    #[state(key = "title")]
    title: GlobalState<String>,
    #[state(key = "funding_category")]
    funding_category: GlobalState<u64>,
    #[state(key = "focus")]
    focus: GlobalState<u64>,
    #[state(key = "funding_type")]
    funding_type: GlobalState<u64>,
    #[state(key = "requested_amount")]
    requested_amount: GlobalState<u64>,
    #[state(key = "locked_amount")]
    locked_amount: GlobalState<u64>,
    #[state(key = "discussion_duration")]
    discussion_duration: GlobalState<u64>,
    #[state(key = "voting_duration")]
    voting_duration: GlobalState<u64>,
    #[state(key = "quorum_threshold")]
    quorum_threshold: GlobalState<u64>,
    #[state(key = "weighted_quorum_threshold")]
    weighted_quorum_threshold: GlobalState<u64>,

    // Proposal Vote
    #[state(key = "assigned_members")]
    assigned_members: GlobalState<u64>,
    #[state(key = "assigned_votes")]
    assigned_votes: GlobalState<u64>,
    #[state(key = "voted_members")]
    voted_members: GlobalState<u64>,
    #[state(key = "boycotted_members")]
    boycotted_members: GlobalState<u64>,
    #[state(key = "approvals")]
    approvals: GlobalState<u64>,
    #[state(key = "rejections")]
    rejections: GlobalState<u64>,
    #[state(key = "nulls")]
    nulls: GlobalState<u64>,

    // Boxes
    #[state(key_prefix = "V")]
    voters: BoxMap<Address, u64>,
    #[state(key = "M", key_type = "AVMString")]
    metadata: Box<Bytes>,
}

#[avm_sdk::contract(name = "Proposal")]
impl Proposal {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        // Preconditions (matching contract.py __init__ schema assertions).
        assert(tx::global_num_byte_slice() == PROPOSAL_GLOBAL_BYTES);
        assert(tx::global_num_uint() == PROPOSAL_GLOBAL_UINTS);
        assert(tx::local_num_byte_slice() == LOCAL_BYTES);
        assert(tx::local_num_uint() == LOCAL_UINTS);

        // Base State
        self.proposer.set(Address::zero());
        self.registry_app_id.set(0);

        // From xGov Registry
        self.committee_id
            .set(Bytes32::from_bytes_unchecked(Bytes::empty()));
        self.committee_members.set(0);
        self.committee_votes.set(0);
        self.open_proposal_fee.set(0);
        self.daemon_ops_funding_bps.set(0);

        // Time Anchors
        self.open_ts.set(0);
        self.submission_ts.set(0);
        self.vote_open_ts.set(0);

        // Proposal State
        self.status.set(STATUS_EMPTY);
        self.finalized.set(false);
        self.metadata_uploaded.set(false);

        // Proposal Configuration
        self.title.set(String::empty());
        self.funding_category.set(FUNDING_CATEGORY_NULL);
        self.focus.set(FOCUS_NULL);
        self.funding_type.set(FUNDING_NULL);
        self.requested_amount.set(0);
        self.locked_amount.set(0);
        self.discussion_duration.set(0);
        self.voting_duration.set(0);
        self.quorum_threshold.set(0);
        self.weighted_quorum_threshold.set(0);

        // Proposal Vote
        self.assigned_members.set(0);
        self.assigned_votes.set(0);
        self.voted_members.set(0);
        self.boycotted_members.set(0);
        self.approvals.set(0);
        self.rejections.set(0);
        self.nulls.set(0);
    }

    fn get_uint_from_registry_config(&self, global_state_key: &[u8]) -> u64 {
        registry_u64(self.registry_app_id.value(), global_state_key)
    }

    fn get_bytes_from_registry_config(&self, global_state_key: &[u8]) -> Bytes {
        registry_bytes(self.registry_app_id.value(), global_state_key)
    }

    fn is_voting_open(&self) -> bool {
        let elapsed_voting_duration = global::latest_timestamp() - self.vote_open_ts.value();
        elapsed_voting_duration <= self.voting_duration.value()
    }

    fn review_check_authorization(&self) {
        assert(self.is_council());
        assert(self.status.value() == STATUS_APPROVED);
    }

    fn fund_check_authorization(&self) -> Error {
        assert(self.is_registry_call());
        if self.status.value() != STATUS_REVIEWED {
            return error_string(ERR_WRONG_PROPOSAL_STATUS);
        }
        String::empty()
    }

    fn unassign_voters_check_authorization(&self) {
        assert(self.is_xgov_daemon());
        assert(self.status.value() == STATUS_SUBMITTED);
    }

    fn unassign_absentees_check_authorization(&self) -> Error {
        assert(self.is_registry_call());
        if !((self.status.value() == STATUS_APPROVED || self.status.value() == STATUS_REJECTED)
            && !self.finalized.value())
        {
            return error_string(ERR_WRONG_PROPOSAL_STATUS);
        }
        String::empty()
    }

    fn finalize_check_authorization(&self) -> Error {
        assert(self.is_registry_call());
        if self.finalized.value()
            || (self.status.value() != STATUS_EMPTY
                && self.status.value() != STATUS_DRAFT
                && self.status.value() != STATUS_FUNDED
                && self.status.value() != STATUS_BLOCKED
                && self.status.value() != STATUS_REJECTED)
        {
            return error_string(ERR_WRONG_PROPOSAL_STATUS);
        }
        String::empty()
    }

    fn delete_check_authorization(&self) {
        assert(self.is_xgov_daemon());
        assert(self.finalized.value());
    }

    fn vote_check_authorization(&self) -> Error {
        assert(self.is_registry_call());
        if self.status.value() != STATUS_VOTING {
            return error_string(ERR_WRONG_PROPOSAL_STATUS);
        }
        if !self.is_voting_open() {
            return error_string(ERR_VOTING_PERIOD_EXPIRED);
        }
        String::empty()
    }

    fn is_boycott(&self, votes: u64, approvals: u64, rejections: u64) -> bool {
        approvals == votes && rejections == votes
    }

    fn vote_input_validation(&self, voter: Address, approvals: u64, rejections: u64) -> Error {
        if !self.voters.exists(voter) {
            return error_string(ERR_VOTER_NOT_FOUND);
        }

        let votes = self.voters.get(voter);

        if (approvals + rejections > votes) && !self.is_boycott(votes, approvals, rejections) {
            return error_string(ERR_VOTES_INVALID);
        }

        String::empty()
    }

    fn is_plebiscite(&self) -> bool {
        self.voted_members.value() == self.committee_members.value()
    }

    fn scrutiny_check_authorization(&self) {
        assert(self.status.value() == STATUS_VOTING);
        assert(!self.is_voting_open() || self.is_plebiscite());
    }

    fn assign_voters_check_authorization(&self) {
        assert(self.is_xgov_daemon());
        assert(self.status.value() == STATUS_SUBMITTED);
    }

    fn assign_voter_input_validation(&self, voter: Address, voting_power: u64) {
        assert(!self.voters.exists(voter));
        assert(voting_power > 0);
    }

    fn unassign_voter_input_validation(&self, voter: Address, voting_power: u64) {
        assert(self.voters.exists(voter));
        assert(voting_power > 0);
    }

    fn get_discussion_duration(&self, category: u64) -> u64 {
        if category == FUNDING_CATEGORY_SMALL {
            self.get_uint_from_registry_config(GS_KEY_DISCUSSION_DURATION_SMALL)
        } else if category == FUNDING_CATEGORY_MEDIUM {
            self.get_uint_from_registry_config(GS_KEY_DISCUSSION_DURATION_MEDIUM)
        } else {
            self.get_uint_from_registry_config(GS_KEY_DISCUSSION_DURATION_LARGE)
        }
    }

    fn get_voting_duration(&self, category: u64) -> u64 {
        if category == FUNDING_CATEGORY_SMALL {
            self.get_uint_from_registry_config(GS_KEY_VOTING_DURATION_SMALL)
        } else if category == FUNDING_CATEGORY_MEDIUM {
            self.get_uint_from_registry_config(GS_KEY_VOTING_DURATION_MEDIUM)
        } else {
            self.get_uint_from_registry_config(GS_KEY_VOTING_DURATION_LARGE)
        }
    }

    fn assert_draft_and_proposer(&self) {
        assert(self.is_proposer());
        assert(self.status.value() == STATUS_DRAFT && !self.finalized.value());
    }

    fn submit_check_authorization(&self) {
        self.assert_draft_and_proposer();
        let elapsed_discussion_duration = global::latest_timestamp() - self.open_ts.value();
        assert(elapsed_discussion_duration >= self.discussion_duration.value());
    }

    fn drop_check_authorization(&self) -> Error {
        assert(self.is_registry_call());
        if self.status.value() != STATUS_DRAFT || self.finalized.value() {
            return error_string(ERR_WRONG_PROPOSAL_STATUS);
        }
        String::empty()
    }

    fn upload_metadata_check_authorization(&self) {
        self.assert_draft_and_proposer();
    }

    fn upload_metadata_input_validation(&self, payload: Bytes) {
        assert(payload.len() > 0);
    }

    fn open_check_authorization(&self) {
        assert(self.is_proposer());
        assert(self.status.value() == STATUS_EMPTY && !self.finalized.value());
    }

    fn open_input_validation(&self, title: String, funding_type: u64, requested_amount: u64) {
        assert(title.as_bytes().len() <= TITLE_MAX_BYTES);
        assert(title != String::empty());

        assert(funding_type == FUNDING_PROACTIVE || funding_type == FUNDING_RETROACTIVE);

        let min_requested_amount = self.get_uint_from_registry_config(GS_KEY_MIN_REQUESTED_AMOUNT);
        let max_requested_amount_large =
            self.get_uint_from_registry_config(GS_KEY_MAX_REQUESTED_AMOUNT_LARGE);

        assert(requested_amount >= min_requested_amount);
        assert(requested_amount <= max_requested_amount_large);
    }

    fn relative_to_absolute_amount(&self, amount: u64, fraction_in_bps: u64) -> u64 {
        amount * fraction_in_bps / BPS
    }

    fn compute_expected_locked_amount(&self, requested_amount: u64) -> u64 {
        let proposal_commitment_bps =
            self.get_uint_from_registry_config(GS_KEY_PROPOSAL_COMMITMENT_BPS);
        self.relative_to_absolute_amount(requested_amount, proposal_commitment_bps)
    }

    fn open_payment_validation(&self, payment: PaymentTransaction, requested_amount: u64) {
        let expected_lock_amount = self.compute_expected_locked_amount(requested_amount);

        assert(TransactionBase::sender(payment) == self.proposer.value());
        assert(payment.receiver() == global::current_application_address());
        assert(payment.amount() == expected_lock_amount);
    }

    fn get_category(&self, requested_amount: u64) -> u64 {
        let max_requested_amount_small =
            self.get_uint_from_registry_config(GS_KEY_MAX_REQUESTED_AMOUNT_SMALL);
        let max_requested_amount_medium =
            self.get_uint_from_registry_config(GS_KEY_MAX_REQUESTED_AMOUNT_MEDIUM);
        if requested_amount <= max_requested_amount_small {
            FUNDING_CATEGORY_SMALL
        } else if requested_amount <= max_requested_amount_medium {
            FUNDING_CATEGORY_MEDIUM
        } else {
            FUNDING_CATEGORY_LARGE
        }
    }

    fn check_registry_not_paused(&self) {
        let registry_paused = self.get_uint_from_registry_config(GS_KEY_PAUSED_REGISTRY);
        assert(registry_paused == 0);
    }

    #[allow(dead_code)]
    fn is_creator(&self) -> bool {
        tx::sender() == global::creator_address()
    }

    fn is_proposer(&self) -> bool {
        tx::sender() == self.proposer.value()
    }

    fn is_council(&self) -> bool {
        tx::sender()
            == Address::from_bytes(self.get_bytes_from_registry_config(GS_KEY_XGOV_COUNCIL))
    }

    fn is_xgov_daemon(&self) -> bool {
        tx::sender() == Address::from_bytes(self.get_bytes_from_registry_config(GS_KEY_XGOV_DAEMON))
    }

    fn is_registry_call(&self) -> bool {
        global::caller_application_id().0 == self.registry_app_id.value()
    }

    fn pay(&self, receiver: Address, amount: u64) {
        AbiPayment::new(receiver, amount).submit();
    }

    fn transfer_locked_amount(&self, receiver: Address) {
        self.pay(receiver, self.locked_amount.value());
        self.locked_amount.set(0);
    }

    fn assert_same_app_and_method(&self, group_index: u64) {
        assert(Transaction(group_index).application_id() == global::current_application_id());
        assert(tx::group_app_arg(group_index, 0) == tx::app_arg(0));
    }

    fn compute_quorum_threshold(&self) -> u64 {
        let quorum_min_bps = self.get_uint_from_registry_config(GS_KEY_QUORUM_SMALL);
        let quorum_max_bps = self.get_uint_from_registry_config(GS_KEY_QUORUM_LARGE);
        let delta_quorum_bps = quorum_max_bps - quorum_min_bps;

        let amount_min = self.get_uint_from_registry_config(GS_KEY_MIN_REQUESTED_AMOUNT);
        let amount_max = self.get_uint_from_registry_config(GS_KEY_MAX_REQUESTED_AMOUNT_LARGE);
        let delta_amount = amount_max - amount_min;

        let quorum_bps = quorum_min_bps
            + delta_quorum_bps * (self.requested_amount.value() - amount_min) / delta_amount;
        self.relative_to_absolute_amount(self.committee_members.value(), quorum_bps)
    }

    fn compute_weighted_quorum_threshold(&self) -> u64 {
        let weighted_quorum_min_bps =
            self.get_uint_from_registry_config(GS_KEY_WEIGHTED_QUORUM_SMALL);
        let weighted_quorum_max_bps =
            self.get_uint_from_registry_config(GS_KEY_WEIGHTED_QUORUM_LARGE);
        let delta_weighted_quorum_bps = weighted_quorum_max_bps - weighted_quorum_min_bps;

        let amount_min = self.get_uint_from_registry_config(GS_KEY_MIN_REQUESTED_AMOUNT);
        let amount_max = self.get_uint_from_registry_config(GS_KEY_MAX_REQUESTED_AMOUNT_LARGE);
        let delta_amount = amount_max - amount_min;

        let weighted_quorum_bps = weighted_quorum_min_bps
            + delta_weighted_quorum_bps * (self.requested_amount.value() - amount_min)
                / delta_amount;
        self.relative_to_absolute_amount(self.committee_votes.value(), weighted_quorum_bps)
    }

    fn is_quorum_voters_reached(&self) -> bool {
        let threshold = self.quorum_threshold.value();
        let quorum_defined = threshold > 0;
        ((self.voted_members.value() - self.boycotted_members.value()) >= threshold)
            & quorum_defined
    }

    fn is_weighted_quorum_votes_reached(&self) -> bool {
        let threshold = self.weighted_quorum_threshold.value();
        let weighted_quorum_defined = threshold > 0;
        let total_votes = self.approvals.value() + self.rejections.value() + self.nulls.value();
        (total_votes >= threshold) & weighted_quorum_defined
    }

    fn has_majority_approved(&self) -> bool {
        self.approvals.value() > self.rejections.value()
    }

    fn is_proposal_approved(&self) -> bool {
        self.is_quorum_voters_reached()
            && self.is_weighted_quorum_votes_reached()
            && self.has_majority_approved()
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, proposer: Address) {
        assert(global::caller_application_id().0 != 0);

        // Set Proposal Base State
        self.proposer.set(proposer);
        self.registry_app_id.set(global::caller_application_id().0);

        // Set values from xGov Registry
        self.committee_id.set(Bytes32::from_bytes_unchecked(
            self.get_bytes_from_registry_config(GS_KEY_COMMITTEE_ID),
        ));
        self.committee_members
            .set(self.get_uint_from_registry_config(GS_KEY_COMMITTEE_MEMBERS));
        self.committee_votes
            .set(self.get_uint_from_registry_config(GS_KEY_COMMITTEE_VOTES));
        self.open_proposal_fee
            .set(self.get_uint_from_registry_config(GS_KEY_OPEN_PROPOSAL_FEE));
        self.daemon_ops_funding_bps
            .set(self.get_uint_from_registry_config(GS_KEY_DAEMON_OPS_FUNDING_BPS));
    }

    #[avm_sdk::method(events = ["Opened"])]
    pub fn open(
        &self,
        payment: PaymentTransaction,
        title: String,
        funding_type: u64,
        requested_amount: u64,
        focus: arc4::UInt8,
    ) {
        self.check_registry_not_paused();

        self.open_check_authorization();

        self.open_input_validation(title, funding_type, requested_amount);
        self.open_payment_validation(payment, requested_amount);

        // Configure Proposal
        self.title.set(title);
        self.funding_category
            .set(self.get_category(requested_amount));
        self.funding_type.set(funding_type);
        self.requested_amount.set(requested_amount);
        self.focus.set(focus.as_u64());
        self.locked_amount.set(payment.amount());

        // Configure category dependent values
        assert(self.funding_category.value() != FUNDING_CATEGORY_NULL);
        assert(self.requested_amount.value() != 0);
        self.discussion_duration
            .set(self.get_discussion_duration(self.funding_category.value()));
        self.voting_duration
            .set(self.get_voting_duration(self.funding_category.value()));
        self.quorum_threshold.set(self.compute_quorum_threshold());
        self.weighted_quorum_threshold
            .set(self.compute_weighted_quorum_threshold());

        // Update Proposal State and time anchors
        self.status.set(STATUS_DRAFT);
        self.open_ts.set(global::latest_timestamp());

        arc4::emit(Opened {
            funding_type: to_u8(self.funding_type.value()),
            requested_amount: self.requested_amount.value(),
            category: to_u8(self.funding_category.value()),
            round: global::round(),
        });
    }

    #[avm_sdk::method]
    pub fn upload_metadata(&self, payload: Bytes, is_first_in_group: bool) {
        self.check_registry_not_paused();

        self.upload_metadata_check_authorization();
        self.upload_metadata_input_validation(payload);

        self.metadata_uploaded.set(true);

        if is_first_in_group {
            // clear and write the metadata to the box
            let _ = self.metadata.delete();
            self.metadata.set(payload);
        } else {
            // append the metadata to the box
            let old_size = self.metadata.length();
            self.metadata.resize(old_size + payload.len());
            self.metadata.replace(old_size, payload);
        }
    }

    #[avm_sdk::method]
    pub fn drop(&self) -> String {
        let error = self.drop_check_authorization();
        if error != String::empty() {
            return error;
        }

        self.transfer_locked_amount(self.proposer.value());

        let _ = self.metadata.delete();
        self.finalized.set(true);

        String::empty()
    }

    #[avm_sdk::method]
    pub fn submit(&self) {
        self.check_registry_not_paused();

        self.submit_check_authorization();

        assert(self.metadata_uploaded.value());

        self.pay(
            Address::from_bytes(self.get_bytes_from_registry_config(GS_KEY_XGOV_DAEMON)),
            self.relative_to_absolute_amount(
                self.open_proposal_fee.value(),
                self.daemon_ops_funding_bps.value(),
            ),
        );
        self.status.set(STATUS_SUBMITTED);
        self.submission_ts.set(global::latest_timestamp());
    }

    fn _assign_voter(&self, voter: Address, voting_power: u64) {
        self.assign_voter_input_validation(voter, voting_power);

        self.voters.set(voter, voting_power);
        self.assigned_members.set(self.assigned_members.value() + 1);
        self.assigned_votes
            .set(self.assigned_votes.value() + voting_power);
    }

    fn _unassign_voter(&self, voter: Address, voting_power: u64) {
        self.unassign_voter_input_validation(voter, voting_power);

        self.assigned_members.set(self.assigned_members.value() - 1);
        self.assigned_votes
            .set(self.assigned_votes.value() - voting_power);
        let _ = self.voters.delete(voter);
    }

    #[avm_sdk::method(events = ["Submitted"])]
    pub fn assign_voters(&self, voters: Array<CommitteeMember>) {
        self.assign_voters_check_authorization();

        if tx::group_index() == 0 {
            // Check that the entire group calls the same app and method
            let mut i = 1;
            while i < global::group_size() {
                self.assert_same_app_and_method(i);
                i += 1;
            }
        } else {
            // Check that the first transaction in the group calls the same app and method
            self.assert_same_app_and_method(0);
        }

        let len = voters.len();
        let mut i = 0;
        while i < len {
            let voter = voters.get(i);
            self._assign_voter(voter.address, voter.voting_power);
            i += 1;
        }

        if self.assigned_members.value() == self.committee_members.value() {
            assert(self.assigned_votes.value() == self.committee_votes.value());
            self.status.set(STATUS_VOTING);
            let vote_open_ts = global::latest_timestamp();
            self.vote_open_ts.set(vote_open_ts);

            arc4::emit(Submitted {
                vote_opening: vote_open_ts,
                vote_closing: vote_open_ts + self.voting_duration.value(),
                quorum_voters: to_u32(self.quorum_threshold.value()),
                weighted_quorum_votes: to_u32(self.weighted_quorum_threshold.value()),
                round: global::round(),
            });
        }
    }

    #[avm_sdk::method(events = ["Vote"])]
    pub fn vote(&self, voter: Address, approvals: u64, rejections: u64) -> String {
        let error = self.vote_check_authorization();
        if error != String::empty() {
            return error;
        }

        let error = self.vote_input_validation(voter, approvals, rejections);
        let votes;
        let nulls;
        let boycotted;
        if error == String::empty() {
            votes = self.voters.get(voter);

            self.voted_members.set(self.voted_members.value() + 1);
            if self.is_boycott(votes, approvals, rejections) {
                self.boycotted_members
                    .set(self.boycotted_members.value() + 1);
                boycotted = true;

                nulls = 0;
            } else {
                boycotted = false;

                nulls = votes - approvals - rejections;

                self.approvals.set(self.approvals.value() + approvals);
                self.rejections.set(self.rejections.value() + rejections);
                self.nulls.set(self.nulls.value() + nulls);
            }
        } else {
            return error;
        }

        self._unassign_voter(voter, votes);

        let xgov = Address::from_bytes_unchecked(self.voters.box_key(voter).extract_from(1));
        arc4::emit(Vote {
            xgov,
            approvals: to_u32(approvals),
            rejections: to_u32(rejections),
            nulls: to_u32(nulls),
            boycotted,
            total_voters: to_u32(self.voted_members.value()),
            total_boycott: to_u32(self.boycotted_members.value()),
            total_approvals: to_u32(self.approvals.value()),
            total_rejections: to_u32(self.rejections.value()),
            total_nulls: to_u32(self.nulls.value()),
            round: global::round(),
        });

        String::empty()
    }

    #[avm_sdk::method(events = ["Scrutiny"])]
    pub fn scrutiny(&self) {
        self.check_registry_not_paused();

        self.scrutiny_check_authorization();

        let is_approved = self.is_proposal_approved();

        if is_approved {
            self.status.set(STATUS_APPROVED);
        } else {
            self.status.set(STATUS_REJECTED);
            self.transfer_locked_amount(self.proposer.value());
        }

        arc4::emit(Scrutiny {
            approved: is_approved,
            plebiscite: self.is_plebiscite(),
            round: global::round(),
        });
    }

    #[avm_sdk::method]
    pub fn unassign_absentees(&self, absentees: Array<Address>) -> String {
        let error = self.unassign_absentees_check_authorization();
        if error != String::empty() {
            return error;
        }

        // remove absentee
        let len = absentees.len();
        let mut i = 0;
        while i < len {
            let absentee = absentees.get(i);
            if !self.voters.exists(absentee) {
                return error_string(ERR_VOTER_NOT_FOUND);
            }
            let votes = self.voters.get(absentee);
            self._unassign_voter(absentee, votes);
            i += 1;
        }

        String::empty()
    }

    #[avm_sdk::method(events = ["Review"])]
    pub fn review(&self, block: bool) {
        self.review_check_authorization();

        // check no assigned voters
        assert(self.assigned_members.value() == 0);

        if block {
            self.status.set(STATUS_BLOCKED);

            // slashing: send locked amount to the registry treasury
            let reg_app = AppId(self.registry_app_id.value());
            self.transfer_locked_amount(reg_app.address());
        } else {
            self.status.set(STATUS_REVIEWED);

            // refund the locked amount to the proposer
            self.transfer_locked_amount(self.proposer.value());
        }

        arc4::emit(Review {
            veto: block,
            round: global::round(),
        });
    }

    #[avm_sdk::method]
    pub fn fund(&self) -> String {
        let error = self.fund_check_authorization();
        if error != String::empty() {
            return error;
        }

        self.status.set(STATUS_FUNDED);

        String::empty()
    }

    #[avm_sdk::method]
    pub fn unassign_voters(&self, voters: Array<Address>) {
        self.unassign_voters_check_authorization();
        if tx::group_index() == 0 {
            // Check that the entire group calls the same app and method
            let mut i = 1;
            while i < global::group_size() {
                self.assert_same_app_and_method(i);
                i += 1;
            }
        } else {
            // Check that the first transaction in the group calls the same app and method
            self.assert_same_app_and_method(0);
        }

        // remove voters
        let len = voters.len();
        let mut i = 0;
        while i < len {
            let voter = voters.get(i);
            if self.voters.exists(voter) {
                let votes = self.voters.get(voter);
                self._unassign_voter(voter, votes);
            }
            i += 1;
        }
    }

    #[avm_sdk::method]
    pub fn finalize(&self) -> String {
        let error = self.finalize_check_authorization();
        if error != String::empty() {
            return error;
        }

        // check no assigned voters
        if self.assigned_members.value() > 0 {
            return error_string(ERR_VOTERS_ASSIGNED);
        }

        // refund the locked amount for DRAFT proposals
        // for REJECTED proposals, the locked amount is already refunded in the scrutiny method
        // for EMPTY, FUNDED, or BLOCKED proposals, the locked amount is not refundable
        if self.status.value() == STATUS_DRAFT {
            self.transfer_locked_amount(self.proposer.value());
        }
        let reg_app = AppId(self.registry_app_id.value());
        let current_app = global::current_application_address();
        self.pay(
            reg_app.address(),
            current_app.balance() - current_app.min_balance(),
        );
        self.finalized.set(true);

        String::empty()
    }

    #[avm_sdk::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {
        self.delete_check_authorization();

        // delete metadata box if it exists
        let _ = self.metadata.delete();

        let reg_app = AppId(self.registry_app_id.value());
        self.pay(
            reg_app.address(),
            global::current_application_address().balance(),
        );
    }

    #[avm_sdk::method(readonly)]
    pub fn get_state(&self) -> ProposalTypedGlobalState {
        ProposalTypedGlobalState {
            proposer: self.proposer.value(),
            registry_app_id: self.registry_app_id.value(),
            title: self.title.value(),
            open_ts: self.open_ts.value(),
            submission_ts: self.submission_ts.value(),
            vote_open_ts: self.vote_open_ts.value(),
            status: self.status.value(),
            finalized: self.finalized.value(),
            funding_category: self.funding_category.value(),
            focus: arc4::UInt8::from_u64(self.focus.value()),
            funding_type: self.funding_type.value(),
            requested_amount: self.requested_amount.value(),
            locked_amount: self.locked_amount.value(),
            committee_id: self.committee_id.value(),
            committee_members: self.committee_members.value(),
            committee_votes: self.committee_votes.value(),
            voted_members: self.voted_members.value(),
            boycotted_members: self.boycotted_members.value(),
            approvals: self.approvals.value(),
            rejections: self.rejections.value(),
            nulls: self.nulls.value(),
        }
    }

    #[avm_sdk::method(readonly)]
    pub fn get_voter_box(&self, voter_address: Address) -> (u64, bool) {
        let exists = self.voters.exists(voter_address);
        let votes = if exists {
            self.voters.get(voter_address)
        } else {
            0
        };

        (votes, exists)
    }

    #[avm_sdk::method(readonly)]
    pub fn get_voting_state(&self) -> VotingState {
        VotingState {
            quorum_voters: to_u32(self.quorum_threshold.value()),
            weighted_quorum_votes: to_u32(self.weighted_quorum_threshold.value()),
            total_voters: to_u32(self.voted_members.value()),
            total_boycott: to_u32(self.boycotted_members.value()),
            total_approvals: to_u32(self.approvals.value()),
            total_rejections: to_u32(self.rejections.value()),
            total_nulls: to_u32(self.nulls.value()),
            quorum_reached: self.is_quorum_voters_reached(),
            weighted_quorum_reached: self.is_weighted_quorum_votes_reached(),
            majority_approved: self.has_majority_approved(),
            plebiscite: self.is_plebiscite(),
        }
    }

    #[avm_sdk::method]
    pub fn op_up(&self) {}
}
