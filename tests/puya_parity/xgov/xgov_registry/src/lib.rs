//! Port of xgov-beta-sc's `XGovRegistry`
//! (`tests/references/xgov-beta-sc/smart_contracts/xgov_registry/contract.py`).

#![no_std]

use avm_sdk::arc4;
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, Arc4Codec, Array, BoxMap, Bytes, FixedArray, GlobalState, StateBox, String,
    TxnType, assert, global, intrinsics, itxn, size_of, template_var, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[path = "../../registry_events.rs"]
mod registry_events;
use registry_events::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "XGovRegistry",
    state_totals(global_bytes = 28, global_uints = 36, local_bytes = 0, local_uints = 0)
)]
pub struct XGovRegistry {
    // Role-Based Access Control (RBAC)
    #[state(key = "xgov_manager")]
    xgov_manager: GlobalState<Address>,
    #[state(key = "xgov_subscriber")]
    xgov_subscriber: GlobalState<Address>,
    #[state(key = "xgov_payor")]
    xgov_payor: GlobalState<Address>,
    #[state(key = "xgov_council")]
    xgov_council: GlobalState<Address>,
    #[state(key = "kyc_provider")]
    kyc_provider: GlobalState<Address>,
    #[state(key = "committee_manager")]
    committee_manager: GlobalState<Address>,
    #[state(key = "xgov_daemon")]
    xgov_daemon: GlobalState<Address>,

    // Registry Control States
    #[state(key = "paused_registry")]
    paused_registry: GlobalState<bool>,
    #[state(key = "paused_proposals")]
    paused_proposals: GlobalState<bool>,

    // xGov Treasury
    #[state(key = "outstanding_funds")]
    outstanding_funds: GlobalState<u64>,

    // Fees
    #[state(key = "xgov_fee")]
    xgov_fee: GlobalState<u64>,
    #[state(key = "proposer_fee")]
    proposer_fee: GlobalState<u64>,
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

    // xGov Committee
    #[state(key = "committee_id")]
    committee_id: GlobalState<Bytes32>,
    #[state(key = "committee_members")]
    committee_members: GlobalState<u64>,
    #[state(key = "committee_votes")]
    committee_votes: GlobalState<u64>,
    #[state(key = "max_committee_size")]
    max_committee_size: GlobalState<u64>,

    // Counters
    #[state(key = "xgovs")]
    xgovs: GlobalState<u64>,
    #[state(key = "pending_proposals")]
    pending_proposals: GlobalState<u64>,
    #[state(key = "request_id")]
    request_id: GlobalState<u64>,

    // Boxes
    #[state(key = "pa")]
    proposal_approval_program: StateBox<Bytes>,
    #[state(key_prefix = "x")]
    xgov_box: BoxMap<Address, XGovBoxValue>,
    #[state(key_prefix = "r")]
    request_box: BoxMap<u64, XGovSubscribeRequestBoxValue>,
    #[state(key_prefix = "ru")]
    request_unsubscribe_box: BoxMap<u64, XGovSubscribeRequestBoxValue>,
    #[state(key_prefix = "p")]
    proposer_box: BoxMap<Address, ProposerBoxValue>,
    // Declared here just for MBR calculation purposes, not to be used
    #[state(key_prefix = "V")]
    voters: BoxMap<Address, u64>,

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

#[avm_sdk::contract(name = "XGovRegistry")]
impl XGovRegistry {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        // Preconditions (matching contract.py __init__ schema assertions).
        assert(tx::global_num_byte_slice() == REGISTRY_GLOBAL_BYTES);
        assert(tx::global_num_uint() == REGISTRY_GLOBAL_UINTS);
        assert(tx::local_num_byte_slice() == LOCAL_BYTES);
        assert(tx::local_num_uint() == LOCAL_UINTS);

        self.xgov_manager.set(Address::zero());
        self.xgov_subscriber.set(Address::zero());
        self.xgov_payor.set(Address::zero());
        self.xgov_council.set(Address::zero());
        self.kyc_provider.set(Address::zero());
        self.committee_manager.set(Address::zero());
        self.xgov_daemon.set(Address::zero());

        self.paused_registry.set(false);
        self.paused_proposals.set(false);

        self.outstanding_funds.set(0);

        self.xgov_fee.set(0);
        self.proposer_fee.set(0);
        self.open_proposal_fee.set(0);
        self.daemon_ops_funding_bps.set(0);
        self.proposal_commitment_bps.set(0);

        self.min_requested_amount.set(0);
        self.max_requested_amount_small.set(0);
        self.max_requested_amount_medium.set(0);
        self.max_requested_amount_large.set(0);

        self.discussion_duration_small.set(0);
        self.discussion_duration_medium.set(0);
        self.discussion_duration_large.set(0);
        self.discussion_duration_xlarge.set(0);
        self.voting_duration_small.set(0);
        self.voting_duration_medium.set(0);
        self.voting_duration_large.set(0);
        self.voting_duration_xlarge.set(0);

        self.quorum_small.set(0);
        self.quorum_medium.set(0);
        self.quorum_large.set(0);

        self.weighted_quorum_small.set(0);
        self.weighted_quorum_medium.set(0);
        self.weighted_quorum_large.set(0);

        self.committee_id.set(Bytes32::zero());
        self.committee_members.set(0);
        self.committee_votes.set(0);
        self.max_committee_size.set(0);

        self.xgovs.set(0);
        self.pending_proposals.set(0);
        self.request_id.set(0);

        self.absence_tolerance.set(0);
        self.governance_period.set(0);
        self.committee_grace_period.set(0);
        self.committee_last_anchor.set(0);
    }

    // ============================================================================
    // Helpers
    // ============================================================================

    fn entropy(&self) -> Bytes {
        template_var::<Bytes>("entropy")
    }

    fn is_xgov_manager(&self) -> bool {
        tx::sender() == self.xgov_manager.value()
    }

    fn is_xgov_payor(&self) -> bool {
        tx::sender() == self.xgov_payor.value()
    }

    fn is_xgov_subscriber(&self) -> bool {
        tx::sender() == self.xgov_subscriber.value()
    }

    fn is_xgov_committee_manager(&self) -> bool {
        tx::sender() == self.committee_manager.value()
    }

    fn has_xgov_status(&self, a: Address) -> bool {
        self.xgov_box.exists(a)
    }

    fn caller_is_xgov_or_voting_address(&self, xgov_address: Address) -> bool {
        tx::sender() == xgov_address
            || tx::sender() == self.xgov_box.get(xgov_address).voting_address
    }

    fn _is_proposal(&self, proposal: AppId) -> bool {
        proposal.creator() == global::current_application_address()
    }

    fn get_proposal_status(&self, proposal: AppId) -> u64 {
        let (status, status_exists) =
            intrinsics::app_global_get_ex_u64(proposal.0, Bytes::from_slice(GS_KEY_STATUS));
        assert(status_exists);
        status
    }

    fn get_proposal_proposer(&self, proposal: AppId) -> Address {
        let (proposer_bytes, proposer_exists) =
            intrinsics::app_global_get_ex_bytes(proposal.0, Bytes::from_slice(GS_KEY_PROPOSER));
        assert(proposer_exists);
        Address::from_bytes(proposer_bytes)
    }

    fn get_proposal_requested_amount(&self, proposal: AppId) -> u64 {
        let (requested_amount, requested_amount_exists) = intrinsics::app_global_get_ex_u64(
            proposal.0,
            Bytes::from_slice(GS_KEY_REQUESTED_AMOUNT),
        );
        assert(requested_amount_exists);
        requested_amount
    }

    fn compute_available_funds(&self) -> u64 {
        let app_address = global::current_application_address();
        let spendable_funds = app_address.balance() - app_address.min_balance();
        assert(spendable_funds > self.outstanding_funds.value());
        spendable_funds - self.outstanding_funds.value()
    }

    fn disburse_funds(&self, recipient: Address, amount: u64) {
        itxn::pay(recipient, amount);
        self.outstanding_funds
            .set(self.outstanding_funds.value() - amount);
    }

    fn valid_xgov_payment(&self, payment: PaymentTransaction) -> bool {
        payment.receiver() == global::current_application_address()
            && payment.amount() == self.xgov_fee.value()
    }

    fn valid_kyc(&self, address: Address) -> bool {
        let proposer = self.proposer_box.get(address);
        proposer.kyc_status && proposer.kyc_expiring > global::latest_timestamp()
    }

    fn relative_to_absolute_amount(&self, amount: u64, fraction_in_bps: u64) -> u64 {
        amount * fraction_in_bps / BPS
    }

    fn calc_box_map_mbr(
        &self,
        key_prefix_length: u64,
        key_type_size: u64,
        value_type_size: u64,
    ) -> u64 {
        (key_prefix_length + key_type_size + value_type_size) * PER_BYTE_IN_BOX_MBR + PER_BOX_MBR
    }

    fn get_committee_anchor(&self) -> u64 {
        let r = global::round();
        r - (r % self.governance_period.value())
    }

    fn set_max_committee_size(
        &self,
        open_proposal_fee: u64,
        daemon_ops_funding_bps: u64,
        voter_mbr: u64,
    ) {
        let daemon_ops_funding =
            self.relative_to_absolute_amount(open_proposal_fee, daemon_ops_funding_bps);

        let to_substract = MAX_MBR_PER_APP + MAX_MBR_PER_BOX + ACCOUNT_MBR + daemon_ops_funding;

        assert(open_proposal_fee > to_substract);

        let mbr_available_for_committee = open_proposal_fee - to_substract;

        self.max_committee_size
            .set(mbr_available_for_committee / voter_mbr);
    }

    fn increment_pending_proposals(&self, proposer: Address) {
        self.pending_proposals
            .set(self.pending_proposals.value() + 1);
        let mut p = self.proposer_box.get(proposer);
        p.active_proposal = true;
        self.proposer_box.set(proposer, p);
    }

    fn decrement_pending_proposals(&self, proposal: AppId) {
        self.pending_proposals
            .set(self.pending_proposals.value() - 1);
        let proposer = self.get_proposal_proposer(proposal);
        let mut p = self.proposer_box.get(proposer);
        p.active_proposal = false;
        self.proposer_box.set(proposer, p);
    }

    fn make_xgov_box(&self, voting_address: Address) -> XGovBoxValue {
        XGovBoxValue {
            voting_address,
            tolerated_absences: self.absence_tolerance.value(),
            last_vote_timestamp: 0,
            subscription_round: global::round(),
        }
    }

    fn subscribe_xgov_and_emit(&self, xgov_address: Address, voting_address: Address) {
        assert(!self.has_xgov_status(xgov_address));
        self.xgov_box
            .set(xgov_address, self.make_xgov_box(voting_address));
        self.xgovs.set(self.xgovs.value() + 1);
        arc4::emit(XGovSubscribed {
            xgov: xgov_address,
            delegate: voting_address,
            round: global::round(),
        });
    }

    fn unsubscribe_xgov_and_emit(&self, xgov_address: Address) {
        assert(self.has_xgov_status(xgov_address));
        let _ = self.xgov_box.delete(xgov_address);
        self.xgovs.set(self.xgovs.value() - 1);
        arc4::emit(XGovUnsubscribed {
            xgov: xgov_address,
            round: global::round(),
        });
    }

    fn make_proposer_box(
        &self,
        active_proposal: bool,
        kyc_status: bool,
        kyc_expiring: u64,
    ) -> ProposerBoxValue {
        ProposerBoxValue {
            active_proposal,
            kyc_status,
            kyc_expiring,
        }
    }

    // ============================================================================
    // ABI Methods
    // ============================================================================

    #[avm_sdk::method(create = "require")]
    pub fn create(&self) {
        self.xgov_manager.set(tx::sender());
        assert(self.entropy() == template_var::<Bytes>("entropy"));
    }

    #[avm_sdk::method]
    pub fn init_proposal_contract(&self, size: u64) {
        assert(self.is_xgov_manager());
        if self.proposal_approval_program.exists() {
            self.proposal_approval_program.resize(size);
        } else {
            let _created = self.proposal_approval_program.create_with_size(size);
        }
    }

    #[avm_sdk::method]
    pub fn load_proposal_contract(&self, offset: u64, data: Bytes) {
        assert(self.is_xgov_manager());
        self.proposal_approval_program.replace(offset, data);
    }

    #[avm_sdk::method]
    pub fn delete_proposal_contract_box(&self) {
        assert(self.is_xgov_manager());
        let _ = self.proposal_approval_program.delete();
    }

    #[avm_sdk::method]
    pub fn pause_registry(&self) {
        assert(self.is_xgov_manager());
        self.paused_registry.set(true);
    }

    #[avm_sdk::method]
    pub fn pause_proposals(&self) {
        assert(self.is_xgov_manager());
        self.paused_proposals.set(true);
    }

    #[avm_sdk::method]
    pub fn resume_registry(&self) {
        assert(self.is_xgov_manager());
        self.paused_registry.set(false);
    }

    #[avm_sdk::method]
    pub fn resume_proposals(&self) {
        assert(self.is_xgov_manager());
        self.paused_proposals.set(false);
    }

    #[avm_sdk::method]
    pub fn set_xgov_manager(&self, manager: Address) {
        assert(self.is_xgov_manager());
        self.xgov_manager.set(manager);
    }

    #[avm_sdk::method]
    pub fn set_payor(&self, payor: Address) {
        assert(self.is_xgov_manager());
        self.xgov_payor.set(payor);
    }

    #[avm_sdk::method]
    pub fn set_xgov_council(&self, council: Address) {
        assert(self.is_xgov_manager());
        self.xgov_council.set(council);
    }

    #[avm_sdk::method]
    pub fn set_xgov_subscriber(&self, subscriber: Address) {
        assert(self.is_xgov_manager());
        self.xgov_subscriber.set(subscriber);
    }

    #[avm_sdk::method]
    pub fn set_kyc_provider(&self, provider: Address) {
        assert(self.is_xgov_manager());
        self.kyc_provider.set(provider);
    }

    #[avm_sdk::method]
    pub fn set_committee_manager(&self, manager: Address) {
        assert(self.is_xgov_manager());
        self.committee_manager.set(manager);
    }

    #[avm_sdk::method]
    pub fn set_xgov_daemon(&self, xgov_daemon: Address) {
        assert(self.is_xgov_manager());
        self.xgov_daemon.set(xgov_daemon);
    }

    #[avm_sdk::method]
    pub fn config_xgov_registry(&self, config: XGovRegistryConfig) {
        assert(self.is_xgov_manager());

        let xgov_box_mbr = self.calc_box_map_mbr(
            self.xgov_box.key_prefix().len(),
            size_of::<Address>(),
            size_of::<XGovBoxValue>(),
        );

        let xgov_request_box_mbr = self.calc_box_map_mbr(
            self.request_box.key_prefix().len(),
            size_of::<u64>(),
            size_of::<XGovSubscribeRequestBoxValue>(),
        );

        let proposer_box_mbr = self.calc_box_map_mbr(
            self.proposer_box.key_prefix().len(),
            size_of::<Address>(),
            size_of::<ProposerBoxValue>(),
        );

        let voter_mbr = self.calc_box_map_mbr(
            self.voters.key_prefix().len(),
            size_of::<Address>(),
            size_of::<u64>(),
        );

        assert(config.xgov_fee >= xgov_box_mbr && config.xgov_fee >= xgov_request_box_mbr);

        assert(config.proposer_fee >= proposer_box_mbr);

        let min_requested_amount = config.min_requested_amount;
        let max_amount_0 = config.max_requested_amount.get(0);
        let max_amount_1 = config.max_requested_amount.get(1);
        let max_amount_2 = config.max_requested_amount.get(2);
        assert(
            0 < min_requested_amount
                && min_requested_amount < max_amount_0
                && max_amount_0 < max_amount_1
                && max_amount_1 < max_amount_2,
        );

        self.set_max_committee_size(
            config.open_proposal_fee,
            config.daemon_ops_funding_bps,
            voter_mbr,
        );

        let discussion_0 = config.discussion_duration.get(0);
        let discussion_1 = config.discussion_duration.get(1);
        let discussion_2 = config.discussion_duration.get(2);
        let discussion_3 = config.discussion_duration.get(3);
        assert(
            0 < discussion_0
                && discussion_0 <= discussion_1
                && discussion_1 <= discussion_2
                && discussion_2 <= discussion_3,
        );

        let voting_0 = config.voting_duration.get(0);
        let voting_1 = config.voting_duration.get(1);
        let voting_2 = config.voting_duration.get(2);
        let voting_3 = config.voting_duration.get(3);
        assert(
            0 < voting_0 && voting_0 <= voting_1 && voting_1 <= voting_2 && voting_2 <= voting_3,
        );

        let quorum_0 = config.quorum.get(0);
        let quorum_2 = config.quorum.get(2);
        assert(0 < quorum_0 && quorum_0 < quorum_2);

        let weighted_quorum_0 = config.weighted_quorum.get(0);
        let weighted_quorum_2 = config.weighted_quorum.get(2);
        assert(0 < weighted_quorum_0 && weighted_quorum_0 < weighted_quorum_2);

        self.xgov_fee.set(config.xgov_fee);
        self.proposer_fee.set(config.proposer_fee);
        self.open_proposal_fee.set(config.open_proposal_fee);
        self.daemon_ops_funding_bps
            .set(config.daemon_ops_funding_bps);
        self.proposal_commitment_bps
            .set(config.proposal_commitment_bps);

        self.min_requested_amount.set(config.min_requested_amount);
        self.max_requested_amount_small.set(max_amount_0);
        self.max_requested_amount_medium.set(max_amount_1);
        self.max_requested_amount_large.set(max_amount_2);

        self.discussion_duration_small.set(discussion_0);
        self.discussion_duration_medium.set(discussion_1);
        self.discussion_duration_large.set(discussion_2);
        self.discussion_duration_xlarge.set(discussion_3);

        self.voting_duration_small.set(voting_0);
        self.voting_duration_medium.set(voting_1);
        self.voting_duration_large.set(voting_2);
        self.voting_duration_xlarge.set(voting_3);

        self.quorum_small.set(quorum_0);
        self.quorum_medium.set(0);
        self.quorum_large.set(quorum_2);

        self.weighted_quorum_small.set(weighted_quorum_0);
        self.weighted_quorum_medium.set(0);
        self.weighted_quorum_large.set(weighted_quorum_2);

        self.absence_tolerance.set(config.absence_tolerance);
        self.governance_period.set(config.governance_period);
        self.committee_grace_period
            .set(config.committee_grace_period);
    }

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update_xgov_registry(&self) {
        assert(self.is_xgov_manager());
    }

    #[avm_sdk::method]
    pub fn subscribe_xgov(&self, voting_address: Address, payment: PaymentTransaction) {
        assert(!self.paused_registry.value());
        assert(!self.has_xgov_status(tx::sender()));
        assert(self.valid_xgov_payment(payment));

        self.subscribe_xgov_and_emit(tx::sender(), voting_address);
    }

    #[avm_sdk::method]
    pub fn unsubscribe_xgov(&self) {
        assert(!self.paused_registry.value());
        assert(self.has_xgov_status(tx::sender()));

        self.unsubscribe_xgov_and_emit(tx::sender());
    }

    #[avm_sdk::method]
    pub fn unsubscribe_absentee(&self, xgov_address: Address) {
        assert(!self.paused_registry.value());
        assert(self.has_xgov_status(xgov_address));
        assert(self.xgov_box.get(xgov_address).tolerated_absences == 0);

        self.unsubscribe_xgov_and_emit(xgov_address);
    }

    #[avm_sdk::method]
    pub fn request_subscribe_xgov(
        &self,
        xgov_address: Address,
        owner_address: Address,
        relation_type: u64,
        payment: PaymentTransaction,
    ) {
        assert(tx::sender() == owner_address);
        assert(!self.paused_registry.value());
        assert(!self.has_xgov_status(xgov_address));
        assert(self.valid_xgov_payment(payment));

        let rid = self.request_id.value();
        self.request_box.set(
            rid,
            XGovSubscribeRequestBoxValue {
                xgov_addr: xgov_address,
                owner_addr: owner_address,
                relation_type,
            },
        );

        self.request_id.set(self.request_id.value() + 1);
    }

    #[avm_sdk::method]
    pub fn approve_subscribe_xgov(&self, request_id: u64) {
        assert(self.is_xgov_subscriber());

        let request = self.request_box.get(request_id);
        let xgov_address = request.xgov_addr;
        let voting_address = request.owner_addr;
        assert(!self.has_xgov_status(xgov_address));

        self.subscribe_xgov_and_emit(xgov_address, voting_address);

        let _ = self.request_box.delete(request_id);
    }

    #[avm_sdk::method]
    pub fn reject_subscribe_xgov(&self, request_id: u64) {
        assert(self.is_xgov_subscriber());

        let _ = self.request_box.delete(request_id);
    }

    #[avm_sdk::method]
    pub fn request_unsubscribe_xgov(
        &self,
        xgov_address: Address,
        owner_address: Address,
        relation_type: u64,
        payment: PaymentTransaction,
    ) {
        assert(tx::sender() == owner_address);
        assert(!self.paused_registry.value());
        assert(self.has_xgov_status(xgov_address));
        assert(self.valid_xgov_payment(payment));

        let ruid = self.request_id.value();
        self.request_unsubscribe_box.set(
            ruid,
            XGovSubscribeRequestBoxValue {
                xgov_addr: xgov_address,
                owner_addr: owner_address,
                relation_type,
            },
        );

        self.request_id.set(self.request_id.value() + 1);
    }

    #[avm_sdk::method]
    pub fn approve_unsubscribe_xgov(&self, request_id: u64) {
        assert(self.is_xgov_subscriber());

        let xgov_address = self.request_unsubscribe_box.get(request_id).xgov_addr;
        assert(self.has_xgov_status(xgov_address));

        self.unsubscribe_xgov_and_emit(xgov_address);

        let _ = self.request_unsubscribe_box.delete(request_id);
    }

    #[avm_sdk::method]
    pub fn reject_unsubscribe_xgov(&self, request_id: u64) {
        assert(self.is_xgov_subscriber());

        let _ = self.request_unsubscribe_box.delete(request_id);
    }

    #[avm_sdk::method]
    pub fn set_voting_account(&self, xgov_address: Address, voting_address: Address) {
        assert(!self.paused_registry.value());
        assert(self.has_xgov_status(xgov_address));
        assert(self.caller_is_xgov_or_voting_address(xgov_address));

        let mut xgov = self.xgov_box.get(xgov_address);
        xgov.voting_address = voting_address;
        self.xgov_box.set(xgov_address, xgov);
    }

    #[avm_sdk::method]
    pub fn subscribe_proposer(&self, payment: PaymentTransaction) {
        assert(!self.paused_registry.value());

        assert(!self.proposer_box.exists(tx::sender()));
        assert(payment.receiver() == global::current_application_address());
        assert(payment.amount() == self.proposer_fee.value());

        self.proposer_box
            .set(tx::sender(), self.make_proposer_box(false, false, 0));

        arc4::emit(ProposerSubscribed {
            proposer: tx::sender(),
            round: global::round(),
        });
    }

    #[avm_sdk::method]
    pub fn set_proposer_kyc(&self, proposer: Address, kyc_status: bool, kyc_expiring: u64) {
        assert(tx::sender() == self.kyc_provider.value());
        assert(self.proposer_box.exists(proposer));

        let active_proposal = self.proposer_box.get(proposer).active_proposal;

        self.proposer_box.set(
            proposer,
            self.make_proposer_box(active_proposal, kyc_status, kyc_expiring),
        );

        arc4::emit(ProposerKYC {
            proposer,
            valid_kyc: self.valid_kyc(proposer),
            round: global::round(),
        });
    }

    #[avm_sdk::method]
    pub fn declare_committee(&self, committee_id: Bytes32, size: u64, votes: u64) {
        assert(self.is_xgov_committee_manager());
        assert(committee_id.len() == COMMITTEE_ID_LENGTH);
        assert(size > 0);
        assert(votes > 0);
        assert(size <= self.max_committee_size.value());

        self.committee_id.set(committee_id);
        self.committee_members.set(size);
        self.committee_votes.set(votes);
        self.committee_last_anchor.set(self.get_committee_anchor());

        arc4::emit(NewCommittee {
            committee_id,
            size: arc4::checked_u64_to_u32(size),
            votes: arc4::checked_u64_to_u32(votes),
            round: global::round(),
        });
    }

    #[avm_sdk::method]
    pub fn open_proposal(&self, payment: PaymentTransaction) -> u64 {
        assert(!self.paused_registry.value());
        assert(!self.paused_proposals.value());

        let committee_anchor = self.get_committee_anchor();
        let committee_delay = global::round() - committee_anchor;
        assert(
            committee_anchor == self.committee_last_anchor.value()
                || committee_delay <= self.committee_grace_period.value(),
        );

        assert(self.proposer_box.exists(tx::sender()));
        assert(!self.proposer_box.get(tx::sender()).active_proposal);
        assert(self.valid_kyc(tx::sender()));

        assert(tx::fee() >= (global::min_txn_fee() * 3));

        assert(payment.receiver() == global::current_application_address());
        assert(payment.amount() == self.open_proposal_fee.value());

        let mbr_before = global::current_application_address().balance();

        assert(self.proposal_approval_program.exists());

        let compiled_clear_state = Bytes::from_slice(&PROPOSAL_CLEAR_STATE_PROGRAM);

        let bytes_per_page = BYTES_PER_APP_PAGE;
        let proposal_approval_len = self.proposal_approval_program.length_checked();
        let total_size = proposal_approval_len + compiled_clear_state.len();
        let total_pages = total_size / bytes_per_page;

        assert(total_pages == PROPOSAL_APPROVAL_PAGES);
        let bytes_last_page = proposal_approval_len - (total_pages - 1) * bytes_per_page;
        let page_1 = self
            .proposal_approval_program
            .extract(0 * bytes_per_page, bytes_per_page);
        let page_2 = self
            .proposal_approval_program
            .extract(1 * bytes_per_page, bytes_last_page);

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_extra_program_pages(total_pages);
        itxn::field_global_num_byte_slice(PROPOSAL_GLOBAL_BYTES);
        itxn::field_global_num_uint(PROPOSAL_GLOBAL_UINTS);
        itxn::field_clear_state_program_pages(compiled_clear_state);
        itxn::field_approval_program_pages(page_1);
        itxn::field_approval_program_pages(page_2);
        itxn::field_application_args(Bytes::from_slice(PROPOSAL_CREATE_SELECTOR));
        itxn::field_application_args(tx::sender().arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        let proposal_id = itxn::created_application_id();

        let mbr_after = global::current_application_address().balance();

        itxn::pay(
            AppId(proposal_id.0).address(),
            self.open_proposal_fee.value() - (mbr_after - mbr_before),
        );

        self.increment_pending_proposals(tx::sender());

        arc4::emit(NewProposal {
            proposal_id: proposal_id.0,
            proposer: tx::sender(),
            round: global::round(),
        });

        proposal_id.0
    }

    #[avm_sdk::method]
    pub fn vote_proposal(
        &self,
        proposal_id: u64,
        xgov_address: Address,
        approval_votes: u64,
        rejection_votes: u64,
    ) {
        assert(!self.paused_registry.value());

        assert(self._is_proposal(AppId(proposal_id)));
        assert(self.has_xgov_status(xgov_address));
        assert(self.caller_is_xgov_or_voting_address(xgov_address));

        let mut xgov = self.xgov_box.get(xgov_address);
        xgov.tolerated_absences = self.absence_tolerance.value();
        xgov.last_vote_timestamp = global::latest_timestamp();
        self.xgov_box.set(xgov_address, xgov);

        let error = arc4::abi_call_3_ret::<Address, u64, u64, String>(
            AppId(proposal_id),
            VOTE_SELECTOR,
            xgov_address,
            approval_votes,
            rejection_votes,
        );

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error);
            let tail_bytes = tail.as_bytes();
            if tail_bytes == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort()
            } else if tail_bytes == Bytes::from_slice(ERR_VOTER_NOT_FOUND.as_bytes()) {
                avm_sdk::abort()
            } else if tail_bytes == Bytes::from_slice(ERR_VOTES_INVALID.as_bytes()) {
                avm_sdk::abort()
            } else if tail_bytes == Bytes::from_slice(ERR_VOTING_PERIOD_EXPIRED.as_bytes()) {
                avm_sdk::abort()
            } else {
                avm_sdk::abort()
            }
        } else {
            assert(error == String::empty());
        }
    }

    #[avm_sdk::method]
    pub fn unassign_absentee_from_proposal(&self, proposal_id: u64, absentees: Array<Address>) {
        assert(!self.paused_registry.value());

        assert(self._is_proposal(AppId(proposal_id)));

        let error = arc4::abi_call_1_ret::<Array<Address>, String>(
            AppId(proposal_id),
            UNASSIGN_ABSENTEES_SELECTOR,
            absentees,
        );

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error);
            let tail_bytes = tail.as_bytes();
            if tail_bytes == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort()
            } else if tail_bytes == Bytes::from_slice(ERR_VOTER_NOT_FOUND.as_bytes()) {
                avm_sdk::abort()
            } else {
                avm_sdk::abort()
            }
        } else {
            assert(error == String::empty());
        }

        let len = absentees.len();
        let mut i = 0u64;
        while i < len {
            let absentee = absentees.get(i);
            if self.has_xgov_status(absentee) {
                let mut xgov = self.xgov_box.get(absentee);
                if xgov.tolerated_absences > 0 {
                    xgov.tolerated_absences -= 1;
                    self.xgov_box.set(absentee, xgov);
                    if xgov.tolerated_absences == 0 {
                        self.unsubscribe_xgov_and_emit(absentee);
                    }
                }
            }
            i += 1;
        }
    }

    #[avm_sdk::method]
    pub fn pay_grant_proposal(&self, proposal_id: u64) {
        assert(self.is_xgov_payor());

        assert(self._is_proposal(AppId(proposal_id)));

        let proposer = self.get_proposal_proposer(AppId(proposal_id));
        let requested_amount = self.get_proposal_requested_amount(AppId(proposal_id));

        assert(self.proposer_box.exists(proposer));

        assert(self.valid_kyc(proposer));

        assert(self.outstanding_funds.value() >= requested_amount);

        self.disburse_funds(proposer, requested_amount);

        let error = arc4::abi_call_0_ret::<String>(AppId(proposal_id), FUND_SELECTOR);

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error);
            let tail_bytes = tail.as_bytes();
            if tail_bytes == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort()
            } else {
                avm_sdk::abort()
            }
        } else {
            assert(error == String::empty());
        }
    }

    #[avm_sdk::method]
    pub fn finalize_proposal(&self, proposal_id: u64) {
        let proposal_status = self.get_proposal_status(AppId(proposal_id));
        if proposal_status == STATUS_EMPTY || proposal_status == STATUS_DRAFT {
            assert(tx::sender() == self.xgov_daemon.value());
        }

        assert(self._is_proposal(AppId(proposal_id)));

        let error = arc4::abi_call_0_ret::<String>(AppId(proposal_id), FINALIZE_SELECTOR);

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error);
            let tail_bytes = tail.as_bytes();
            if tail_bytes == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort()
            } else if tail_bytes == Bytes::from_slice(ERR_VOTERS_ASSIGNED.as_bytes()) {
                avm_sdk::abort()
            } else {
                avm_sdk::abort()
            }
        } else {
            assert(error == String::empty());
        }

        self.decrement_pending_proposals(AppId(proposal_id));
    }

    #[avm_sdk::method]
    pub fn drop_proposal(&self, proposal_id: u64) {
        assert(!self.paused_registry.value());

        assert(self._is_proposal(AppId(proposal_id)));

        let proposer = self.get_proposal_proposer(AppId(proposal_id));
        assert(tx::sender() == proposer);

        let error = arc4::abi_call_0_ret::<String>(AppId(proposal_id), DROP_SELECTOR);

        if is_arc65_error(error) {
            let tail = arc65_error_tail(error);
            let tail_bytes = tail.as_bytes();
            if tail_bytes == Bytes::from_slice(ERR_WRONG_PROPOSAL_STATUS.as_bytes()) {
                avm_sdk::abort()
            } else {
                avm_sdk::abort()
            }
        } else {
            assert(error == String::empty());
        }

        self.decrement_pending_proposals(AppId(proposal_id));
    }

    #[avm_sdk::method]
    pub fn deposit_funds(&self, payment: PaymentTransaction) {
        assert(payment.receiver() == global::current_application_address());
        self.outstanding_funds
            .set(self.outstanding_funds.value() + payment.amount());
    }

    #[avm_sdk::method]
    pub fn withdraw_funds(&self, amount: u64) {
        assert(self.is_xgov_manager());
        assert(amount <= self.outstanding_funds.value());
        assert(tx::fee() >= (global::min_txn_fee() * 2));
        self.outstanding_funds
            .set(self.outstanding_funds.value() - amount);

        itxn::pay(self.xgov_manager.value(), amount);
    }

    #[avm_sdk::method]
    pub fn withdraw_available_funds(&self, amount: u64) {
        assert(self.is_xgov_payor());
        assert(tx::fee() >= (global::min_txn_fee() * 2));
        assert(amount <= self.compute_available_funds());
        itxn::pay(self.xgov_payor.value(), amount);
    }

    #[avm_sdk::method(readonly)]
    pub fn get_available_funds(&self) -> u64 {
        self.compute_available_funds()
    }

    #[avm_sdk::method(readonly)]
    pub fn get_state(&self) -> TypedGlobalState {
        TypedGlobalState {
            paused_registry: self.paused_registry.value(),
            paused_proposals: self.paused_proposals.value(),
            xgov_manager: self.xgov_manager.value(),
            xgov_payor: self.xgov_payor.value(),
            xgov_council: self.xgov_council.value(),
            xgov_subscriber: self.xgov_subscriber.value(),
            kyc_provider: self.kyc_provider.value(),
            committee_manager: self.committee_manager.value(),
            xgov_daemon: self.xgov_daemon.value(),
            xgov_fee: self.xgov_fee.value(),
            proposer_fee: self.proposer_fee.value(),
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
            outstanding_funds: self.outstanding_funds.value(),
            pending_proposals: self.pending_proposals.value(),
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
    pub fn get_xgov_box(&self, xgov_address: Address) -> (XGovBoxValue, bool) {
        let exists = self.has_xgov_status(xgov_address);
        let val = if exists {
            self.xgov_box.get(xgov_address)
        } else {
            XGovBoxValue {
                voting_address: Address::zero(),
                tolerated_absences: 0,
                last_vote_timestamp: 0,
                subscription_round: 0,
            }
        };

        (val, exists)
    }

    #[avm_sdk::method(readonly)]
    pub fn get_proposer_box(&self, proposer_address: Address) -> (ProposerBoxValue, bool) {
        let exists = self.proposer_box.exists(proposer_address);
        let val = if exists {
            self.proposer_box.get(proposer_address)
        } else {
            ProposerBoxValue {
                active_proposal: false,
                kyc_status: false,
                kyc_expiring: 0,
            }
        };

        (val, exists)
    }

    #[avm_sdk::method(readonly)]
    pub fn get_request_box(&self, request_id: u64) -> (XGovSubscribeRequestBoxValue, bool) {
        let exists = self.request_box.exists(request_id);
        let val = if exists {
            self.request_box.get(request_id)
        } else {
            XGovSubscribeRequestBoxValue {
                xgov_addr: Address::zero(),
                owner_addr: Address::zero(),
                relation_type: 0,
            }
        };

        (val, exists)
    }

    #[avm_sdk::method(readonly)]
    pub fn get_request_unsubscribe_box(
        &self,
        request_id: u64,
    ) -> (XGovSubscribeRequestBoxValue, bool) {
        let exists = self.request_unsubscribe_box.exists(request_id);
        let val = if exists {
            self.request_unsubscribe_box.get(request_id)
        } else {
            XGovSubscribeRequestBoxValue {
                xgov_addr: Address::zero(),
                owner_addr: Address::zero(),
                relation_type: 0,
            }
        };

        (val, exists)
    }

    #[avm_sdk::method]
    pub fn is_proposal(&self, proposal_id: u64) {
        assert(self._is_proposal(AppId(proposal_id)));
    }

    #[avm_sdk::method]
    pub fn op_up(&self) {}
}
