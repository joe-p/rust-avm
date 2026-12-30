//! Port of Akita's `Poll` (`smart_contracts/poll/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4;
use puya_sdk::gtxn::{AppCallTxn, PaymentTransaction};
use puya_sdk::{
    Address, Array, BoxMap, Bytes, GlobalState, String, TxnType, global, intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "Poll",
)]
pub struct Poll {
    r#type: GlobalState<arc4::UInt8>,
    #[state(name = "gateID")]
    gate_id: GlobalState<u64>,
    #[state(name = "endTime")]
    end_time: GlobalState<u64>,
    #[state(name = "optionCount")]
    option_count: GlobalState<u64>,
    #[state(name = "maxSelected")]
    max_selected: GlobalState<u64>,
    #[state(name = "boxCount")]
    box_count: GlobalState<u64>,
    funder: GlobalState<FunderInfo>,
    question: GlobalState<String>,
    #[state(name = "optionOne")]
    option_one: GlobalState<String>,
    #[state(name = "optionTwo")]
    option_two: GlobalState<String>,
    #[state(name = "optionThree")]
    option_three: GlobalState<String>,
    #[state(name = "optionFour")]
    option_four: GlobalState<String>,
    #[state(name = "optionFive")]
    option_five: GlobalState<String>,
    #[state(name = "votesOne")]
    votes_one: GlobalState<u64>,
    #[state(name = "votesTwo")]
    votes_two: GlobalState<u64>,
    #[state(name = "votesThree")]
    votes_three: GlobalState<u64>,
    #[state(name = "votesFour")]
    votes_four: GlobalState<u64>,
    #[state(name = "votesFive")]
    votes_five: GlobalState<u64>,
    // The shared Akita base state (`version`, `akitaDAO`) comes from the
    // `AkitaBaseState` trait implemented below.
    #[state(key_prefix = "")]
    votes: BoxMap<Address, Bytes>,
}

impl AkitaBaseState for Poll {}

#[puya_sdk::contract(
    name = "Poll",
)]
impl Poll {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.votes_one.set(0);
        self.votes_two.set(0);
        self.votes_three.set(0);
        self.votes_four.set(0);
        self.votes_five.set(0);
    }

    fn add_impact_to_option(&self, option: u64, impact: u64) {
        if option == 0 {
            self.votes_one.set(self.votes_one.value() + impact);
        } else if option == 1 {
            self.votes_two.set(self.votes_two.value() + impact);
        } else if option == 2 {
            self.votes_three.set(self.votes_three.value() + impact);
        } else if option == 3 {
            self.votes_four.set(self.votes_four.value() + impact);
        } else if option == 4 {
            self.votes_five.set(self.votes_five.value() + impact);
        }
    }

    fn create_vote(&self, votes: Array<u64>) {
        let poll_type = self.r#type.value().as_u64();
        let mut impact: u64 = 1;
        if poll_type == POLL_TYPE_SINGLE_CHOICE_IMPACT as u64
            || poll_type == POLL_TYPE_MULTIPLE_CHOICE_IMPACT as u64
        {
            impact = get_user_impact(self.akita_dao().value(), tx::sender());
        }

        if poll_type == POLL_TYPE_SINGLE_CHOICE as u64
            || poll_type == POLL_TYPE_SINGLE_CHOICE_IMPACT as u64
        {
            puya_sdk::logged_assert!(votes.len() == 1, "errIvct");
            let vote = votes.get(0);
            puya_sdk::logged_assert!(vote <= self.option_count.value() - 1, "errIvop");
            self.add_impact_to_option(vote, impact);
        } else {
            puya_sdk::logged_assert!(votes.len() <= self.max_selected.value(), "errIvct");
            let len = votes.len();
            let mut i: u64 = 0;
            while i < len {
                let vote = votes.get(i);
                puya_sdk::logged_assert!(vote <= self.option_count.value() - 1, "errIvop");
                let mut j = i + 1;
                while j < len {
                    puya_sdk::logged_assert!(vote != votes.get(j), "errIvop");
                    j += 1;
                }
                self.add_impact_to_option(vote, impact);
                i += 1;
            }
        }

        let _ = intrinsics::box_create(self.votes.box_key(tx::sender()), 0);
        self.box_count.set(self.box_count.value() + 1);
    }

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        akitaDAO: u64,
        r#type: arc4::UInt8,
        endTime: u64,
        maxSelected: u64,
        funder: FunderInfo,
        question: String,
        options: Array<String>,
        gateID: u64,
    ) {
        puya_sdk::logged_assert!(
            global::caller_application_id().0 != 0,
            "errBdep"
        );
        puya_sdk::logged_assert!(global::latest_timestamp() < endTime, "errIetm");
        let pt = r#type.as_u64();
        puya_sdk::logged_assert!(
            pt == POLL_TYPE_SINGLE_CHOICE as u64
                || pt == POLL_TYPE_MULTIPLE_CHOICE as u64
                || pt == POLL_TYPE_SINGLE_CHOICE_IMPACT as u64
                || pt == POLL_TYPE_MULTIPLE_CHOICE_IMPACT as u64,
            "errIpty"
        );

        self.akita_dao().set(akitaDAO);
        self.r#type.set(r#type);
        self.gate_id.set(gateID);
        self.end_time.set(endTime);
        self.funder.set(funder);
        self.question.set(question);

        puya_sdk::logged_assert!(
            options.len() >= 2 && options.len() <= 5,
            "errIopc"
        );

        if pt == POLL_TYPE_MULTIPLE_CHOICE as u64
            || pt == POLL_TYPE_MULTIPLE_CHOICE_IMPACT as u64
        {
            puya_sdk::logged_assert!(
                maxSelected >= 2 && maxSelected <= options.len() - 1,
                "errImxs"
            );
            self.max_selected.set(maxSelected);
        }

        self.option_count.set(options.len());
        self.box_count.set(0);

        self.option_one.set(options.get(0));
        self.option_two.set(options.get(1));
        if options.len() >= 3 {
            self.option_three.set(options.get(2));
        }
        if options.len() >= 4 {
            self.option_four.set(options.get(3));
        }
        if options.len() >= 5 {
            self.option_five.set(options.get(4));
        }
    }

    #[puya_sdk::method(name = "deleteBoxes")]
    pub fn delete_boxes(&self, addresses: Array<Address>) {
        puya_sdk::logged_assert!(
            global::latest_timestamp() > self.end_time.value(),
            "errPact"
        );
        puya_sdk::logged_assert!(
            tx::sender() == self.funder.value().account,
            "errNcre"
        );

        let len = addresses.len();
        let mut i: u64 = 0;
        while i < len {
            let address = addresses.get(i);
            puya_sdk::logged_assert!(self.votes.exists(address), "errNvot");
            let record = self.votes.box_key(address);
            let _ = self.votes.delete(address);
            let (receiver, amount) = release_deposit(record, address, POLL_VOTES_MBR);

            if can_receive_algo(receiver, amount) {
                itxn::begin();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_receiver(receiver);
                itxn::field_amount(amount);
                itxn::field_note(Bytes::from_str("MBR refund for poll vote"));
                itxn::field_fee(0);
                itxn::submit();
            }

            self.box_count.set(self.box_count.value() - 1);
            i += 1;
        }
    }

    #[puya_sdk::method(name = "deleteApplication", allow_actions = ["DeleteApplication"])]
    pub fn delete_application(&self) {
        puya_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errMcff"
        );
        puya_sdk::logged_assert!(
            global::latest_timestamp() > self.end_time.value(),
            "errPact"
        );
        puya_sdk::logged_assert!(self.box_count.value() == 0, "errShvb");

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(global::creator_address());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method(name = "gatedVote")]
    pub fn gated_vote(
        &self,
        mbrPayment: PaymentTransaction,
        gateTxn: AppCallTxn,
        votes: Array<u64>,
    ) {
        puya_sdk::logged_assert!(
            global::latest_timestamp() <= self.end_time.value(),
            "errPend"
        );
        puya_sdk::logged_assert!(
            !self.votes.exists(tx::sender()),
            "errAvot"
        );
        puya_sdk::logged_assert!(
            votes.len() <= 5 && votes.len() >= 1,
            "errIvot"
        );
        puya_sdk::logged_assert!(
            gate_check(
                gateTxn.group_index(),
                self.akita_dao().value(),
                tx::sender(),
                self.gate_id.value()
            ),
            "errFgte"
        );
        assert_plain_payment(mbrPayment);
        puya_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        puya_sdk::logged_assert!(
            mbrPayment.amount()
                == POLL_VOTES_MBR + sponsor_cost(mbrPayment.sender(), tx::sender()),
            "errIpay"
        );

        self.create_vote(votes);
        record_payer(
            self.votes.box_key(tx::sender()),
            mbrPayment.sender(),
            tx::sender(),
        );
    }

    #[puya_sdk::method(name = "vote")]
    pub fn vote(&self, mbrPayment: PaymentTransaction, votes: Array<u64>) {
        puya_sdk::logged_assert!(
            global::latest_timestamp() <= self.end_time.value(),
            "errPend"
        );
        puya_sdk::logged_assert!(
            !self.votes.exists(tx::sender()),
            "errAvot"
        );
        puya_sdk::logged_assert!(
            votes.len() <= 5 && votes.len() >= 1,
            "errIvot"
        );
        puya_sdk::logged_assert!(self.gate_id.value() == 0, "errHgte");
        assert_plain_payment(mbrPayment);
        puya_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        puya_sdk::logged_assert!(
            mbrPayment.amount()
                == POLL_VOTES_MBR + sponsor_cost(mbrPayment.sender(), tx::sender()),
            "errIpay"
        );

        self.create_vote(votes);
        record_payer(
            self.votes.box_key(tx::sender()),
            mbrPayment.sender(),
            tx::sender(),
        );
    }

    #[puya_sdk::method(name = "hasVoted", readonly)]
    pub fn has_voted(&self, user: Address) -> bool {
        self.votes.exists(user)
    }

}

impl AkitaBase for Poll {}
