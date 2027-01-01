//! Port of Akita's `SubscriptionGuildConsensus`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/guilds/consensus/subscriptions/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiCall, AbiPayment};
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
    TxnType,
    global,
    intrinsics,
    itxn,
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
fn SUBSCRIPTIONS_NEW_SERVICE_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::new_service_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUBSCRIPTIONS_NEW_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::new_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUBSCRIPTIONS_ACTIVATE_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::activate_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUBSCRIPTIONS_SHUTDOWN_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::shutdown_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUBSCRIPTIONS_GET_SUBSCRIPTION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::get_subscription)
}

#[puya_sdk::contract(
    name = "SubscriptionGuildConsensus",
    avm_version = 13,
    state_totals(global_bytes = 8, global_uints = 12)
)]
pub struct SubscriptionGuildConsensus {
    // GLOBAL STATE
    #[state(key = "subscriptions_app")]
    subscriptions: GlobalState<AppId>,
    #[state(key = "sub_approvals", name = "minimumApprovals")]
    minimum_approvals: GlobalState<u64>,
    #[state(name = "offeringCount")]
    offering_count: GlobalState<u64>,
    #[state(name = "offeringEpoch")]
    offering_epoch: GlobalState<u64>,
    #[state(key = "max_offering_weight", name = "maximumWeight")]
    maximum_weight: GlobalState<u64>,

    // BOXES
    #[state(key_prefix = "o")]
    offerings: BoxMap<u64, SubscriptionOfferingState>,
    #[state(key_prefix = "h", name = "offeringHistory")]
    offering_history: BoxMap<SubscriptionOfferingHistoryKey, SubscriptionOfferingCheckpoint>,
    #[state(key_prefix = "s")]
    snapshots: BoxMap<u64, SubscriptionBallotSnapshot>,
    #[state(key = "w", name = "offeringWeights")]
    offering_weights: Box<Bytes>,
}

impl GuildConsensusState for SubscriptionGuildConsensus {}

#[puya_sdk::contract(
    name = "SubscriptionGuildConsensus",
)]
impl SubscriptionGuildConsensus {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.active_ballots().set(0);
        self.activated().set(false);
        self.offering_count.set(0);
        self.offering_epoch.set(0);
        self.maximum_weight.set(0);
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

    fn service_cost(&self) -> u64 {
        AbiCall::new(self.subscriptions.value(), SUBSCRIPTIONS_NEW_SERVICE_COST())
            .args((0u64, 0u64))
            .submit_ret::<u64>()
    }

    fn offerings_mbr(&self, count: u64) -> u64 {
        (self.service_cost() + SUBSCRIPTION_OFFERING_MBR + SUBSCRIPTION_WEIGHT_SLOT_MBR) * count
            + (if self.offering_weights.exists() {
                0
            } else {
                SUBSCRIPTION_WEIGHTS_BOX_MBR
            })
    }

    fn weight_slot(&self, weight: u64) -> u64 {
        let slots = self.offering_weights.length() / 8;
        let mut slot = 0u64;
        while slot < slots {
            puya_sdk::ensure_budget(300);
            if intrinsics::btoi(self.offering_weights.extract(slot * 8, 8)) == weight {
                return slot;
            }
            slot += 1;
        }
        slots
    }

    fn insert_weight(&self, weight: u64) {
        if !self.offering_weights.exists() {
            let _ = self.offering_weights.create(8);
        }
        let slot = self.weight_slot(0);
        if slot == self.offering_weights.length() / 8 {
            self.offering_weights
                .resize(self.offering_weights.length() + 8);
        }
        self.offering_weights
            .replace(slot * 8, intrinsics::itob(weight));
        if weight > self.maximum_weight.value() {
            self.maximum_weight.set(weight);
        }
    }

    fn replace_weight(&self, previous: u64, next: u64) {
        let slot = self.weight_slot(previous);
        puya_sdk::logged_assert!(
            slot < self.offering_weights.length() / 8,
            "errGomi"
        );
        self.offering_weights.replace(slot * 8, intrinsics::itob(next));
        let mut maximum = 0u64;
        let size = self.offering_weights.length();
        let mut offset = 0u64;
        while offset < size {
            puya_sdk::ensure_budget(300);
            let weight = intrinsics::btoi(self.offering_weights.extract(offset, 8));
            if weight > maximum {
                maximum = weight;
            }
            offset += 8;
        }
        self.maximum_weight.set(maximum);
    }

    fn create_service(&self, offering: SubscriptionOffering) -> u64 {
        let subscriptions = self.subscriptions.value();
        let cost = self.service_cost();
        let none = 0u64;
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(subscriptions.address());
        itxn::field_amount(cost);
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(subscriptions);
        itxn::field_fee(0);
        itxn::field_application_args(SUBSCRIPTIONS_NEW_SERVICE());
        itxn::field_application_args(offering.interval.arc4_encode());
        itxn::field_application_args(none.arc4_encode());
        itxn::field_application_args(offering.amount.arc4_encode());
        itxn::field_application_args(none.arc4_encode());
        itxn::field_application_args(none.arc4_encode());
        itxn::field_application_args(self.guild().value().address().arc4_encode());
        itxn::field_application_args(offering.title.arc4_encode());
        itxn::field_application_args(offering.bannerImage.arc4_encode());
        itxn::field_application_args(offering.highlightMessage.arc4_encode());
        itxn::field_application_args(offering.highlightColor.arc4_encode());
        itxn::field_application_args(none.arc4_encode());

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(subscriptions);
        itxn::field_application_args(SUBSCRIPTIONS_ACTIVATE_SERVICE());
        itxn::field_fee(0);
        itxn::submit();
        arc4::abi_return_at::<u64>(1)
    }

    fn refund_unused(
        &self,
        mbrPayment: PaymentTransaction,
        balanceBefore: u64,
        minBalanceBefore: u64,
    ) {
        let paidOut =
            balanceBefore - global::current_application_address().balance();
        let stored = global::current_application_address().min_balance() - minBalanceBefore;
        let refund = mbrPayment.amount() - paidOut - stored;
        if refund > 0 {
            AbiPayment::new(self.guild().value().address(), refund).submit();
        }
    }

    fn current_weight(&self, serviceID: u64) -> u64 {
        if self.offerings.exists(serviceID) {
            self.offerings.get(serviceID).weight
        } else {
            0
        }
    }

    fn weight_at(&self, serviceID: u64, epoch: u64, since: u64) -> u64 {
        if self.offerings.exists(serviceID) && self.offerings.get(serviceID).since <= epoch {
            return self.offerings.get(serviceID).weight;
        }
        let key = SubscriptionOfferingHistoryKey { serviceID, since };
        if since <= epoch && self.offering_history.exists(key) {
            let checkpoint = self.offering_history.get(key);
            if epoch < checkpoint.until {
                return checkpoint.weight;
            }
        }
        0
    }

    fn seasoned(
        &self,
        startDate: u64,
        lastPayment: u64,
        streak: u64,
        interval: u64,
        openedAt: u64,
    ) -> bool {
        if interval == 0 || streak == 0 || lastPayment < startDate {
            return false;
        }
        let lastWindow = (lastPayment - startDate) / interval;
        let firstWindow = if streak > lastWindow {
            0
        } else {
            lastWindow + 1 - streak
        };
        let runStart = if firstWindow == 0 {
            startDate
        } else {
            startDate + (firstWindow + 1) * interval
        };
        runStart + interval <= openedAt
    }

    fn paid_service(&self, account: Address, subscriptionID: u64, openedAt: u64) -> u64 {
        let sub: SubscriptionInfoWithExistence =
            AbiCall::new(self.subscriptions.value(), SUBSCRIPTIONS_GET_SUBSCRIPTION())
                .args((SubscriptionKey {
                    address: account,
                    id: subscriptionID,
                },))
                .submit_ret::<SubscriptionInfoWithExistence>();
        if !sub.exists
            || sub.recipient != global::current_application_address()
            || sub.lastPayment == 0
            || sub.lastPayment + sub.interval < global::latest_timestamp()
        {
            return 0;
        }
        if openedAt != 0
            && !self.seasoned(
                sub.startDate,
                sub.lastPayment,
                sub.streak,
                sub.interval,
                openedAt,
            )
        {
            return 0;
        }
        sub.serviceID
    }

    fn evidence_subscription(&self, evidence: Bytes) -> u64 {
        puya_sdk::logged_assert!(
            evidence.len() == 8 || evidence.len() == 16,
            "errGsub"
        );
        evidence.extract_u64(0)
    }

    fn evidence_since(&self, evidence: Bytes) -> u64 {
        if evidence.len() == 16 {
            evidence.extract_u64(8)
        } else {
            0
        }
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
            self.offering_count.value() > 0 && self.minimum_approvals.value() > 0,
            "errGsub"
        );
        self.validate_guild_settings();
    }

    fn validate_offerings(&self, offerings: Array<SubscriptionOffering>) {
        puya_sdk::logged_assert!(
            offerings.len() > 0
                && self.offering_count.value() + offerings.len() <= MAX_SUBSCRIPTION_OFFERINGS,
            "errGsub"
        );
        let mut i = 0u64;
        while i < offerings.len() {
            puya_sdk::logged_assert!(
                offerings.get(i).weight > 0,
                "errGwgt"
            );
            i += 1;
        }
    }

    fn validate_consensus_action(&self, data: Bytes) -> u64 {
        let code = consensus_action_code(data);
        let payload = consensus_action_payload(data);
        if code == SUBSCRIPTION_ACTION_ADD_OFFERINGS {
            let offerings =
                <SubscriptionConsensusConfiguration as Arc4Codec>::arc4_decode(payload);
            self.validate_offerings(offerings);
            return self.offerings_mbr(offerings.len());
        }
        if code == SUBSCRIPTION_ACTION_SET_OFFERING_WEIGHT {
            let action =
                <SubscriptionActionSetOfferingWeight as Arc4Codec>::arc4_decode(payload);
            puya_sdk::logged_assert!(
                self.offerings.exists(action.serviceID),
                "errGomi"
            );
            puya_sdk::logged_assert!(action.weight > 0, "errGwgt");
            return SUBSCRIPTION_OFFERING_HISTORY_MBR;
        }
        if code == SUBSCRIPTION_ACTION_REMOVE_OFFERING {
            let serviceID =
                <SubscriptionActionRemoveOffering as Arc4Codec>::arc4_decode(payload).serviceID;
            puya_sdk::logged_assert!(
                self.offerings.exists(serviceID),
                "errGomi"
            );
            puya_sdk::logged_assert!(
                self.offering_count.value() > 1,
                "errGlko"
            );
            return SUBSCRIPTION_OFFERING_HISTORY_MBR - SUBSCRIPTION_OFFERING_MBR;
        }
        if code == SUBSCRIPTION_ACTION_SET_MINIMUM_APPROVALS {
            let action =
                <ConsensusActionSetMinimumApprovals as Arc4Codec>::arc4_decode(payload);
            puya_sdk::logged_assert!(
                action.minimumApprovals > 0,
                "errGsub"
            );
            return 0;
        }
        puya_sdk::logged_err!("errGcac");
    }

    fn add_offerings(&self, offerings: Array<SubscriptionOffering>) {
        let mut i = 0u64;
        while i < offerings.len() {
            let offering = offerings.get(i);
            let serviceID = self.create_service(offering);
            let epoch = self.offering_epoch.value() + 1;
            self.offering_epoch.set(epoch);
            self.offerings.set(
                serviceID,
                SubscriptionOfferingState {
                    weight: offering.weight,
                    since: epoch,
                },
            );
            self.insert_weight(offering.weight);
            self.offering_count.set(self.offering_count.value() + 1);
            i += 1;
        }
    }

    fn checkpoint_offering(&self, serviceID: u64) {
        let offering = self.offerings.get(serviceID);
        let epoch = self.offering_epoch.value() + 1;
        self.offering_epoch.set(epoch);
        self.offering_history.set(
            SubscriptionOfferingHistoryKey {
                serviceID,
                since: offering.since,
            },
            SubscriptionOfferingCheckpoint {
                weight: offering.weight,
                until: epoch,
            },
        );
    }

    fn set_offering_weight(&self, serviceID: u64, weight: u64) {
        self.replace_weight(self.offerings.get(serviceID).weight, weight);
        self.checkpoint_offering(serviceID);
        let epoch = self.offering_epoch.value();
        self.offerings.set(
            serviceID,
            SubscriptionOfferingState {
                weight,
                since: epoch,
            },
        );
        if self.activated().value() {
            self.validate_guild_settings();
        }
    }

    fn remove_offering(&self, serviceID: u64) {
        let offering = self.offerings.get(serviceID);
        self.replace_weight(offering.weight, 0);
        let _ = self.offerings.delete(serviceID);
        let epoch = self.offering_epoch.value() + 1;
        self.offering_epoch.set(epoch);
        self.offering_history.set(
            SubscriptionOfferingHistoryKey {
                serviceID,
                since: offering.since,
            },
            SubscriptionOfferingCheckpoint {
                weight: offering.weight,
                until: epoch,
            },
        );
        self.offering_count.set(self.offering_count.value() - 1);
        AbiCall::new(
            self.subscriptions.value(),
            SUBSCRIPTIONS_SHUTDOWN_SERVICE(),
        )
        .args((serviceID,))
        .submit();
        if self.activated().value() {
            self.validate_guild_settings();
        }
    }

    // READ ONLY METHODS ----------------------------------------------------------------------------

    #[puya_sdk::method(name = "validateSettings", readonly)]
    pub fn validate_settings(&self, settings: GuildProposalSettings) {
        validate_settings_base(settings);
        puya_sdk::logged_assert!(
            settings.participation == 0,
            "errGset"
        );
        if self.offering_count.value() > 0 {
            puya_sdk::logged_assert!(
                settings.power <= self.maximum_weight.value(),
                "errGset"
            );
        }
    }

    #[puya_sdk::method(name = "ballotMbr", readonly)]
    pub fn ballot_mbr(&self) -> u64 {
        GUILD_CONSENSUS_BALLOT_MBR + SUBSCRIPTION_SNAPSHOT_MBR
    }

    #[puya_sdk::method(name = "subscriberPowerAt", readonly)]
    pub fn subscriber_power_at(&self, account: Address, proposalID: u64, evidence: Bytes) -> u64 {
        puya_sdk::logged_assert!(
            self.ballots().exists(proposalID) && self.snapshots.exists(proposalID),
            "errGprp"
        );
        let snapshot = self.snapshots.get(proposalID);
        let serviceID = self.paid_service(
            account,
            self.evidence_subscription(evidence),
            snapshot.openedAt,
        );
        if serviceID == 0 {
            0
        } else {
            self.weight_at(
                serviceID,
                snapshot.epoch,
                self.evidence_since(evidence),
            )
        }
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
            let _ = self.snapshots.delete(proposalID);
            AbiPayment::new(
                self.guild().value().address(),
                SUBSCRIPTION_SNAPSHOT_MBR,
            )
            .submit();
        }
        remaining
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
        self.snapshots.set(
            proposalID,
            SubscriptionBallotSnapshot {
                epoch: self.offering_epoch.value(),
                openedAt: global::latest_timestamp(),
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
        self.require_guild();
        record_vote_impl(
            self.guild().value(),
            self.ballots(),
            self.votes(),
            mbrPayment,
            voter,
            proposalID,
            vote,
            self.subscriber_power_at(voter, proposalID, evidence),
        );
    }

    #[puya_sdk::method(name = "proposalPower", readonly)]
    pub fn proposal_power(&self, account: Address, evidence: Bytes, requiredThrough: u64) -> u64 {
        let _ = requiredThrough;
        let serviceID = self.paid_service(
            account,
            self.evidence_subscription(evidence),
            0,
        );
        if serviceID == 0 {
            0
        } else {
            self.current_weight(serviceID)
        }
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, governanceConfig: Bytes) {
        let config =
            <SubscriptionConsensusConfig as Arc4Codec>::arc4_decode(governanceConfig);
        puya_sdk::logged_assert!(
            config.subscriptions > 0 && config.minimumApprovals > 0,
            "errGsub"
        );
        self.initialize_consensus();
        self.subscriptions.set(AppId(config.subscriptions));
        self.minimum_approvals.set(config.minimumApprovals);
    }

    // DRAFT CONFIGURATION --------------------------------------------------------------------------

    #[puya_sdk::method(name = "configurationMbr", readonly)]
    pub fn configuration_mbr(&self, config: Bytes) -> u64 {
        let offerings =
            <SubscriptionConsensusConfiguration as Arc4Codec>::arc4_decode(config);
        self.offerings_mbr(offerings.len())
    }

    #[puya_sdk::method(name = "configure")]
    pub fn configure(&self, mbrPayment: PaymentTransaction, config: Bytes) {
        self.require_guild();
        puya_sdk::logged_assert!(
            !self.activated().value(),
            "errGsub"
        );
        let offerings =
            <SubscriptionConsensusConfiguration as Arc4Codec>::arc4_decode(config);
        self.validate_offerings(offerings);
        puya_sdk::logged_assert!(
            payment_matches(
                mbrPayment,
                self.guild().value().address(),
                global::current_application_address(),
                self.offerings_mbr(offerings.len()),
            ),
            "errGpay"
        );
        let balanceBefore = global::current_application_address().balance();
        let minBalanceBefore = global::current_application_address().min_balance();
        self.add_offerings(offerings);
        self.refund_unused(mbrPayment, balanceBefore, minBalanceBefore);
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
        if code == SUBSCRIPTION_ACTION_SET_MINIMUM_APPROVALS {
            let minimumApprovals =
                arc4::decode_unchecked::<ConsensusActionSetMinimumApprovals>(payload)
                    .minimumApprovals;
            puya_sdk::logged_assert!(
                minimumApprovals <= self.demonstrated_approvals(proposalID),
                "errGlko"
            );
            self.minimum_approvals.set(minimumApprovals);
            return;
        }
        if code == SUBSCRIPTION_ACTION_ADD_OFFERINGS {
            let balanceBefore = global::current_application_address().balance();
            let minBalanceBefore = global::current_application_address().min_balance();
            let offerings =
                arc4::decode_unchecked::<SubscriptionConsensusConfiguration>(payload);
            self.add_offerings(offerings);
            self.refund_unused(mbrPayment, balanceBefore, minBalanceBefore);
        } else if code == SUBSCRIPTION_ACTION_SET_OFFERING_WEIGHT {
            let action =
                arc4::decode_unchecked::<SubscriptionActionSetOfferingWeight>(payload);
            self.set_offering_weight(action.serviceID, action.weight);
        } else if code == SUBSCRIPTION_ACTION_REMOVE_OFFERING {
            let serviceID =
                arc4::decode_unchecked::<SubscriptionActionRemoveOffering>(payload).serviceID;
            self.remove_offering(serviceID);
        } else {
            puya_sdk::logged_err!("errGcac");
        }
    }

}

impl GuildConsensusBase for SubscriptionGuildConsensus {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SubscriptionsAbi {
    #[puya_sdk::method(name = "newServiceCost")]
    fn new_service_cost(&self, arg0: u64, arg1: u64) -> u64;
    #[puya_sdk::method(name = "newService")]
    fn new_service(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64, arg6: puya_sdk::Address, arg7: puya_sdk::String, arg8: puya_sdk::FixedBytes<36>, arg9: u8, arg10: puya_sdk::FixedBytes<3>, arg11: u64) -> u64;
    #[puya_sdk::method(name = "activateService")]
    fn activate_service(&self);
    #[puya_sdk::method(name = "shutdownService")]
    fn shutdown_service(&self, arg0: u64);
    #[puya_sdk::method(name = "getSubscription")]
    fn get_subscription(&self, arg0: (puya_sdk::Address, u64)) -> (bool, puya_sdk::Address, u64, u64, u64, u64, u64, u64, u64, u64, u64);
}

#[allow(dead_code, non_camel_case_types)]
struct SubscriptionsAbiMarker;
impl SubscriptionsAbi for SubscriptionsAbiMarker {}

