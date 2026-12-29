//! Port of xgov-beta-sc's `XgovRegistryMock`
//! (`tests/references/xgov-beta-sc/smart_contracts/xgov_registry_mock/contract.py`).

#![no_std]

use avm_sdk::arc4;
use avm_sdk::arc4::Arc4Codec;
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, Array, Bytes, FixedArray, GlobalState, String, TxnType, assert, global, itxn,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const PROPOSAL_APPROVAL_PAGE1: &[u8] = include_bytes!("proposal_approval_page1.bin");
const PROPOSAL_APPROVAL_PAGE2: &[u8] = include_bytes!("proposal_approval_page2.bin");

const ZERO_COMMITTEE_ID: &[u8; 32] = b"00000000000000000000000000000000";

#[avm_sdk::contract(
    name = "XgovRegistryMock",
    state_totals(global_bytes = 3, global_uints = 29, local_bytes = 0, local_uints = 0)
)]
pub struct XgovRegistryMock {
    // Role-Based Access Control (RBAC)
    #[state(key = "xgov_council")]
    xgov_council: GlobalState<Address>,
    #[state(key = "xgov_daemon")]
    xgov_daemon: GlobalState<Address>,

    // Registry Control States
    #[state(key = "paused_registry")]
    paused_registry: GlobalState<bool>,
    #[state(key = "paused_proposals")]
    paused_proposals: GlobalState<bool>,

    // Fees
    #[state(key = "open_proposal_fee")]
    open_proposal_fee: GlobalState<u64>,
    #[state(key = "daemon_operation_funding_bps")]
    daemon_ops_funding_bps: GlobalState<u64>,
    #[state(key = "proposal_commitment_bps")]
    proposal_commitment_bps: GlobalState<u64>,

    // Requested Amount Limits
    #[state(key = "min_requested_amount")]
    min_requested_amount: GlobalState<u64>,
    #[state(key = "max_requested_amount_small")]
    max_requested_amount_small: GlobalState<u64>,
    #[state(key = "max_requested_amount_medium")]
    max_requested_amount_medium: GlobalState<u64>,
    #[state(key = "max_requested_amount_large")]
    max_requested_amount_large: GlobalState<u64>,

    // Time Limits
    #[state(key = "discussion_duration_small")]
    discussion_duration_small: GlobalState<u64>,
    #[state(key = "discussion_duration_medium")]
    discussion_duration_medium: GlobalState<u64>,
    #[state(key = "discussion_duration_large")]
    discussion_duration_large: GlobalState<u64>,
    #[state(key = "discussion_duration_xlarge")]
    discussion_duration_xlarge: GlobalState<u64>,
    #[state(key = "voting_duration_small")]
    voting_duration_small: GlobalState<u64>,
    #[state(key = "voting_duration_medium")]
    voting_duration_medium: GlobalState<u64>,
    #[state(key = "voting_duration_large")]
    voting_duration_large: GlobalState<u64>,
    #[state(key = "voting_duration_xlarge")]
    voting_duration_xlarge: GlobalState<u64>,

    // xGov Committee
    #[state(key = "committee_id")]
    committee_id: GlobalState<Bytes32>,
    #[state(key = "committee_members")]
    committee_members: GlobalState<u64>,
    #[state(key = "committee_votes")]
    committee_votes: GlobalState<u64>,

    // Quorums
    #[state(key = "quorum_small")]
    quorum_small: GlobalState<u64>,
    #[state(key = "quorum_medium")]
    quorum_medium: GlobalState<u64>,
    #[state(key = "quorum_large")]
    quorum_large: GlobalState<u64>,

    // Weighted Quorums
    #[state(key = "weighted_quorum_small")]
    weighted_quorum_small: GlobalState<u64>,
    #[state(key = "weighted_quorum_medium")]
    weighted_quorum_medium: GlobalState<u64>,
    #[state(key = "weighted_quorum_large")]
    weighted_quorum_large: GlobalState<u64>,

    // New Variables (introduced after MainNet deployment)
    #[state(key = "absence_tolerance")]
    absence_tolerance: GlobalState<u64>,
    #[state(key = "governance_period")]
    governance_period: GlobalState<u64>,
    #[state(key = "committee_grace_period")]
    committee_grace_period: GlobalState<u64>,
    #[state(key = "committee_last_anchor")]
    committee_last_anchor: GlobalState<u64>,
}

#[avm_sdk::contract(name = "XgovRegistryMock")]
impl XgovRegistryMock {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.xgov_council.set(global::zero_address());
        self.xgov_daemon.set(global::zero_address());

        self.paused_registry.set(false);
        self.paused_proposals.set(false);

        self.open_proposal_fee.set(OPEN_PROPOSAL_FEE);
        self.daemon_ops_funding_bps.set(DAEMON_OPS_FUNDING_BPS);
        self.proposal_commitment_bps.set(PROPOSAL_COMMITMENT_BPS);

        self.min_requested_amount.set(MIN_REQUESTED_AMOUNT);
        self.max_requested_amount_small
            .set(MAX_REQUESTED_AMOUNT_SMALL);
        self.max_requested_amount_medium
            .set(MAX_REQUESTED_AMOUNT_MEDIUM);
        self.max_requested_amount_large
            .set(MAX_REQUESTED_AMOUNT_LARGE);

        self.discussion_duration_small
            .set(DISCUSSION_DURATION_SMALL);
        self.discussion_duration_medium
            .set(DISCUSSION_DURATION_MEDIUM);
        self.discussion_duration_large
            .set(DISCUSSION_DURATION_LARGE);
        self.discussion_duration_xlarge
            .set(DISCUSSION_DURATION_XLARGE);
        self.voting_duration_small.set(VOTING_DURATION_SMALL);
        self.voting_duration_medium.set(VOTING_DURATION_MEDIUM);
        self.voting_duration_large.set(VOTING_DURATION_LARGE);
        self.voting_duration_xlarge.set(VOTING_DURATION_XLARGE);

        self.committee_id
            .set(Bytes32::from_const_bytes(ZERO_COMMITTEE_ID));
        self.committee_members.set(0);
        self.committee_votes.set(0);

        self.quorum_small.set(QUORUM_SMALL);
        self.quorum_medium.set(QUORUM_MEDIUM);
        self.quorum_large.set(QUORUM_LARGE);

        self.weighted_quorum_small.set(WEIGHTED_QUORUM_SMALL);
        self.weighted_quorum_medium.set(WEIGHTED_QUORUM_MEDIUM);
        self.weighted_quorum_large.set(WEIGHTED_QUORUM_LARGE);

        self.absence_tolerance.set(ABSENCE_TOLERANCE);
        self.governance_period.set(GOVERNANCE_PERIOD);
        self.committee_grace_period.set(COMMITTEE_GRACE_PERIOD);
        self.committee_last_anchor.set(0);
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self) {}

    #[avm_sdk::method]
    pub fn init_proposal_contract(&self, size: u64) {}

    #[avm_sdk::method]
    pub fn load_proposal_contract(&self, offset: u64, data: Bytes) {}

    #[avm_sdk::method]
    pub fn delete_proposal_contract_box(&self) {}

    #[avm_sdk::method]
    pub fn pause_registry(&self) {
        self.paused_registry.set(true);
    }

    #[avm_sdk::method]
    pub fn pause_proposals(&self) {
        self.paused_proposals.set(true);
    }

    #[avm_sdk::method]
    pub fn resume_registry(&self) {
        self.paused_registry.set(false);
    }

    #[avm_sdk::method]
    pub fn resume_proposals(&self) {
        self.paused_proposals.set(false);
    }

    #[avm_sdk::method]
    pub fn set_xgov_manager(&self, manager: Address) {}

    #[avm_sdk::method]
    pub fn set_payor(&self, payor: Address) {}

    #[avm_sdk::method]
    pub fn set_xgov_council(&self, council: Address) {
        self.xgov_council.set(council);
    }

    #[avm_sdk::method]
    pub fn set_xgov_subscriber(&self, subscriber: Address) {}

    #[avm_sdk::method]
    pub fn set_kyc_provider(&self, provider: Address) {}

    #[avm_sdk::method]
    pub fn set_committee_manager(&self, manager: Address) {}

    #[avm_sdk::method]
    pub fn set_xgov_daemon(&self, xgov_daemon: Address) {
        self.xgov_daemon.set(xgov_daemon);
    }

    #[avm_sdk::method]
    pub fn config_xgov_registry(&self, config: XGovRegistryConfig) {}

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update_xgov_registry(&self) {}

    #[avm_sdk::method]
    pub fn subscribe_xgov(&self, voting_address: Address, payment: PaymentTransaction) {}

    #[avm_sdk::method]
    pub fn unsubscribe_xgov(&self) {}

    #[avm_sdk::method]
    pub fn unsubscribe_absentee(&self, xgov_address: Address) {}

    #[avm_sdk::method]
    pub fn approve_subscribe_xgov(&self, request_id: u64) {}

    #[avm_sdk::method]
    pub fn reject_subscribe_xgov(&self, request_id: u64) {}

    #[avm_sdk::method]
    pub fn request_subscribe_xgov(
        &self,
        xgov_address: Address,
        owner_address: Address,
        relation_type: u64,
        payment: PaymentTransaction,
    ) {
    }

    #[avm_sdk::method]
    pub fn request_unsubscribe_xgov(
        &self,
        xgov_address: Address,
        owner_address: Address,
        relation_type: u64,
        payment: PaymentTransaction,
    ) {
    }

    #[avm_sdk::method]
    pub fn approve_unsubscribe_xgov(&self, request_id: u64) {}

    #[avm_sdk::method]
    pub fn reject_unsubscribe_xgov(&self, request_id: u64) {}

    #[avm_sdk::method]
    pub fn set_voting_account(&self, xgov_address: Address, voting_address: Address) {}

    #[avm_sdk::method]
    pub fn subscribe_proposer(&self, payment: PaymentTransaction) {}

    #[avm_sdk::method]
    pub fn set_proposer_kyc(&self, proposer: Address, kyc_status: bool, kyc_expiring: u64) {}

    #[avm_sdk::method]
    pub fn declare_committee(&self, committee_id: Bytes32, size: u64, votes: u64) {
        self.committee_id.set(committee_id);
        self.committee_members.set(size);
        self.committee_votes.set(votes);
    }

    #[avm_sdk::method]
    pub fn open_proposal(&self, payment: PaymentTransaction) -> u64 {
        0
    }

    #[avm_sdk::method]
    pub fn vote_proposal(
        &self,
        proposal_id: u64,
        xgov_address: Address,
        approval_votes: u64,
        rejection_votes: u64,
    ) {
        let error = arc4::abi_call_3_ret::<Address, u64, u64, String>(
            AppId(proposal_id),
            VOTE_SELECTOR,
            xgov_address,
            approval_votes,
            rejection_votes,
        );

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error).as_bytes();
            if tail == Bytes::from_slice(ERR_UNAUTHORIZED.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_VOTER_NOT_FOUND.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_VOTER_ALREADY_VOTED.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_VOTES_INVALID.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_MISSING_CONFIG.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_VOTING_PERIOD_EXPIRED.as_bytes()) {
                avm_sdk::abort();
            } else {
                avm_sdk::abort();
            }
        }
    }

    #[avm_sdk::method]
    pub fn unassign_absentee_from_proposal(&self, proposal_id: u64, absentees: Array<Address>) {
        let error = arc4::abi_call_1_ret::<Array<Address>, String>(
            AppId(proposal_id),
            UNASSIGN_ABSENTEES_SELECTOR,
            absentees,
        );

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error).as_bytes();
            if tail == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_VOTER_NOT_FOUND.as_bytes()) {
                avm_sdk::abort();
            } else {
                avm_sdk::abort();
            }
        } else {
            assert(error.as_bytes() == Bytes::from_slice(b""));
        }
    }

    #[avm_sdk::method]
    pub fn pay_grant_proposal(&self, proposal_id: u64) {
        let error = arc4::abi_call_0_ret::<String>(AppId(proposal_id), FUND_SELECTOR);

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error).as_bytes();
            if tail == Bytes::from_slice(ERR_UNAUTHORIZED.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort();
            } else {
                avm_sdk::abort();
            }
        }
    }

    #[avm_sdk::method]
    pub fn finalize_proposal(&self, proposal_id: u64) {
        let error = arc4::abi_call_0_ret::<String>(AppId(proposal_id), FINALIZE_SELECTOR);

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error).as_bytes();
            if tail == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_MISSING_CONFIG.as_bytes()) {
                avm_sdk::abort();
            } else if tail == Bytes::from_slice(ERR_VOTERS_ASSIGNED.as_bytes()) {
                avm_sdk::abort();
            } else {
                avm_sdk::abort();
            }
        }
    }

    #[avm_sdk::method]
    pub fn drop_proposal(&self, proposal_id: u64) {
        let error = arc4::abi_call_0_ret::<String>(AppId(proposal_id), DROP_SELECTOR);

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error).as_bytes();
            if tail == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort();
            } else {
                avm_sdk::abort();
            }
        }
    }

    #[avm_sdk::method]
    pub fn deposit_funds(&self, payment: PaymentTransaction) {}

    #[avm_sdk::method]
    pub fn withdraw_funds(&self, amount: u64) {}

    #[avm_sdk::method]
    pub fn withdraw_available_funds(&self, amount: u64) {}

    #[avm_sdk::method(readonly)]
    pub fn get_available_funds(&self) -> u64 {
        0
    }

    #[avm_sdk::method(readonly)]
    pub fn get_state(&self) -> TypedGlobalState {
        TypedGlobalState {
            paused_registry: self.paused_registry.value(),
            paused_proposals: self.paused_proposals.value(),
            xgov_manager: global::zero_address(),
            xgov_payor: global::zero_address(),
            xgov_council: self.xgov_council.value(),
            xgov_subscriber: global::zero_address(),
            kyc_provider: global::zero_address(),
            committee_manager: global::zero_address(),
            xgov_daemon: self.xgov_daemon.value(),
            xgov_fee: 0,
            proposer_fee: 0,
            open_proposal_fee: self.open_proposal_fee.value(),
            daemon_ops_funding_bps: self.daemon_ops_funding_bps.value(),
            proposal_commitment_bps: self.proposal_commitment_bps.value(),
            min_requested_amount: self.min_requested_amount.value(),
            max_requested_amount: FixedArray::from((
                self.max_requested_amount_small.value(),
                self.max_requested_amount_medium.value(),
                self.max_requested_amount_large.value(),
            )),
            discussion_duration: FixedArray::from((
                self.discussion_duration_small.value(),
                self.discussion_duration_medium.value(),
                self.discussion_duration_large.value(),
                self.discussion_duration_xlarge.value(),
            )),
            voting_duration: FixedArray::from((
                self.voting_duration_small.value(),
                self.voting_duration_medium.value(),
                self.voting_duration_large.value(),
                self.voting_duration_xlarge.value(),
            )),
            quorum: FixedArray::from((
                self.quorum_small.value(),
                self.quorum_medium.value(),
                self.quorum_large.value(),
            )),
            weighted_quorum: FixedArray::from((
                self.weighted_quorum_small.value(),
                self.weighted_quorum_medium.value(),
                self.weighted_quorum_large.value(),
            )),
            outstanding_funds: 0,
            pending_proposals: 0,
            committee_id: self.committee_id.value(),
            committee_members: self.committee_members.value(),
            committee_votes: self.committee_votes.value(),
            absence_tolerance: self.absence_tolerance.value(),
            governance_period: self.governance_period.value(),
            committee_grace_period: self.committee_grace_period.value(),
            committee_last_anchor: self.committee_last_anchor.value(),
        }
    }

    #[avm_sdk::method(readonly)]
    pub fn get_xgov_box(&self, xgov_address: Address) -> ((Address, u64, u64, u64), bool) {
        ((global::zero_address(), 0, 0, 0), false)
    }

    #[avm_sdk::method(readonly)]
    pub fn get_proposer_box(&self, proposer_address: Address) -> ((bool, bool, u64), bool) {
        ((false, false, 0), false)
    }

    #[avm_sdk::method(readonly)]
    pub fn get_request_box(&self, request_id: u64) -> ((Address, Address, u64), bool) {
        ((global::zero_address(), global::zero_address(), 0), false)
    }

    #[avm_sdk::method(readonly)]
    pub fn get_request_unsubscribe_box(&self, request_id: u64) -> ((Address, Address, u64), bool) {
        ((global::zero_address(), global::zero_address(), 0), false)
    }

    #[avm_sdk::method]
    pub fn is_proposal(&self, proposal_id: u64) {}

    #[avm_sdk::method]
    pub fn create_empty_proposal(&self, proposer: Address) -> u64 {
        let mbr_before = global::current_application_address().min_balance();

        itxn::begin();
        itxn::field_extra_program_pages(2);
        itxn::field_global_num_byte_slice(PROPOSAL_GLOBAL_BYTES);
        itxn::field_global_num_uint(PROPOSAL_GLOBAL_UINTS);
        itxn::field_clear_state_program_pages(Bytes::from_slice(&PROPOSAL_CLEAR_STATE_PROGRAM));
        itxn::field_approval_program_pages(Bytes::from_slice(PROPOSAL_APPROVAL_PAGE1));
        itxn::field_approval_program_pages(Bytes::from_slice(PROPOSAL_APPROVAL_PAGE2));
        itxn::field_application_args(Bytes::from_slice(PROPOSAL_CREATE_SELECTOR));
        itxn::field_application_args(proposer.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();

        let created_app = itxn::created_application_id();
        let mbr_after = global::current_application_address().min_balance();

        itxn::pay(
            created_app.address(),
            self.open_proposal_fee.value() - (mbr_after - mbr_before),
        );

        created_app.0
    }

    #[avm_sdk::method]
    pub fn op_up(&self) {}
}
