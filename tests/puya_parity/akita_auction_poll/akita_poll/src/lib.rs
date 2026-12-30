//! Port of Akita's `Poll` (`smart_contracts/poll/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::gtxn::{AppCallTxn, PaymentTransaction};
use avm_sdk::{
    Address, Array, BoxMap, Bytes, GlobalState, String, TxnType, global, intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Poll",
    state_totals(global_bytes = 9, global_uints = 11, local_bytes = 0, local_uints = 0)
)]
pub struct Poll {
    #[state(key = "type")]
    poll_type: GlobalState<arc4::UInt8>,
    #[state(key = "gate_id")]
    gateID: GlobalState<u64>,
    #[state(key = "end_time")]
    endTime: GlobalState<u64>,
    #[state(key = "option_count")]
    optionCount: GlobalState<u64>,
    #[state(key = "max_selected")]
    maxSelected: GlobalState<u64>,
    #[state(key = "box_count")]
    boxCount: GlobalState<u64>,
    #[state(key = "funder")]
    funder: GlobalState<FunderInfo>,
    #[state(key = "question")]
    question: GlobalState<String>,
    #[state(key = "option_one")]
    optionOne: GlobalState<String>,
    #[state(key = "option_two")]
    optionTwo: GlobalState<String>,
    #[state(key = "option_three")]
    optionThree: GlobalState<String>,
    #[state(key = "option_four")]
    optionFour: GlobalState<String>,
    #[state(key = "option_five")]
    optionFive: GlobalState<String>,
    #[state(key = "votes_one")]
    votesOne: GlobalState<u64>,
    #[state(key = "votes_two")]
    votesTwo: GlobalState<u64>,
    #[state(key = "votes_three")]
    votesThree: GlobalState<u64>,
    #[state(key = "votes_four")]
    votesFour: GlobalState<u64>,
    #[state(key = "votes_five")]
    votesFive: GlobalState<u64>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key_prefix = "")]
    votes: BoxMap<Address, Bytes>,
}

#[avm_sdk::contract(name = "Poll")]
impl Poll {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.votesOne.set(0);
        self.votesTwo.set(0);
        self.votesThree.set(0);
        self.votesFour.set(0);
        self.votesFive.set(0);
    }

    fn add_impact_to_option(&self, option: u64, impact: u64) {
        if option == 0 {
            self.votesOne.set(self.votesOne.value() + impact);
        } else if option == 1 {
            self.votesTwo.set(self.votesTwo.value() + impact);
        } else if option == 2 {
            self.votesThree.set(self.votesThree.value() + impact);
        } else if option == 3 {
            self.votesFour.set(self.votesFour.value() + impact);
        } else if option == 4 {
            self.votesFive.set(self.votesFive.value() + impact);
        }
    }

    fn create_vote(&self, votes: Array<u64>) {
        let poll_type = self.poll_type.value().as_u64();
        let mut impact: u64 = 1;
        if poll_type == POLL_TYPE_SINGLE_CHOICE_IMPACT as u64
            || poll_type == POLL_TYPE_MULTIPLE_CHOICE_IMPACT as u64
        {
            impact = get_user_impact(self.akitaDAO.value(), tx::sender());
        }

        if poll_type == POLL_TYPE_SINGLE_CHOICE as u64
            || poll_type == POLL_TYPE_SINGLE_CHOICE_IMPACT as u64
        {
            avm_sdk::logged_assert!(votes.len() == 1, "errIvct");
            let vote = votes.get(0);
            avm_sdk::logged_assert!(vote <= self.optionCount.value() - 1, "errIvop");
            self.add_impact_to_option(vote, impact);
        } else {
            avm_sdk::logged_assert!(votes.len() <= self.maxSelected.value(), "errIvct");
            let len = votes.len();
            let mut i: u64 = 0;
            while i < len {
                let vote = votes.get(i);
                avm_sdk::logged_assert!(vote <= self.optionCount.value() - 1, "errIvop");
                let mut j = i + 1;
                while j < len {
                    avm_sdk::logged_assert!(vote != votes.get(j), "errIvop");
                    j += 1;
                }
                self.add_impact_to_option(vote, impact);
                i += 1;
            }
        }

        let _ = intrinsics::box_create(self.votes.box_key(tx::sender()), 0);
        self.boxCount.set(self.boxCount.value() + 1);
    }

    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        akitaDAO: u64,
        poll_type: arc4::UInt8,
        endTime: u64,
        maxSelected: u64,
        funder: FunderInfo,
        question: String,
        options: Array<String>,
        gateID: u64,
    ) {
        avm_sdk::logged_assert!(
            global::caller_application_id().0 != 0,
            "errBdep"
        );
        avm_sdk::logged_assert!(global::latest_timestamp() < endTime, "errIetm");
        let pt = poll_type.as_u64();
        avm_sdk::logged_assert!(
            pt == POLL_TYPE_SINGLE_CHOICE as u64
                || pt == POLL_TYPE_MULTIPLE_CHOICE as u64
                || pt == POLL_TYPE_SINGLE_CHOICE_IMPACT as u64
                || pt == POLL_TYPE_MULTIPLE_CHOICE_IMPACT as u64,
            "errIpty"
        );

        self.akitaDAO.set(akitaDAO);
        self.poll_type.set(poll_type);
        self.gateID.set(gateID);
        self.endTime.set(endTime);
        self.funder.set(funder);
        self.question.set(question);

        avm_sdk::logged_assert!(
            options.len() >= 2 && options.len() <= 5,
            "errIopc"
        );

        if pt == POLL_TYPE_MULTIPLE_CHOICE as u64
            || pt == POLL_TYPE_MULTIPLE_CHOICE_IMPACT as u64
        {
            avm_sdk::logged_assert!(
                maxSelected >= 2 && maxSelected <= options.len() - 1,
                "errImxs"
            );
            self.maxSelected.set(maxSelected);
        }

        self.optionCount.set(options.len());
        self.boxCount.set(0);

        self.optionOne.set(options.get(0));
        self.optionTwo.set(options.get(1));
        if options.len() >= 3 {
            self.optionThree.set(options.get(2));
        }
        if options.len() >= 4 {
            self.optionFour.set(options.get(3));
        }
        if options.len() >= 5 {
            self.optionFive.set(options.get(4));
        }
    }

    #[avm_sdk::method(name = "deleteBoxes")]
    pub fn delete_boxes(&self, addresses: Array<Address>) {
        avm_sdk::logged_assert!(
            global::latest_timestamp() > self.endTime.value(),
            "errPact"
        );
        avm_sdk::logged_assert!(
            tx::sender() == self.funder.value().account,
            "errNcre"
        );

        let len = addresses.len();
        let mut i: u64 = 0;
        while i < len {
            let address = addresses.get(i);
            avm_sdk::logged_assert!(self.votes.exists(address), "errNvot");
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

            self.boxCount.set(self.boxCount.value() - 1);
            i += 1;
        }
    }

    #[avm_sdk::method(name = "deleteApplication", allow_actions = ["DeleteApplication"])]
    pub fn delete_application(&self) {
        avm_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errMcff"
        );
        avm_sdk::logged_assert!(
            global::latest_timestamp() > self.endTime.value(),
            "errPact"
        );
        avm_sdk::logged_assert!(self.boxCount.value() == 0, "errShvb");

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(global::creator_address());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method(name = "gatedVote")]
    pub fn gated_vote(
        &self,
        mbrPayment: PaymentTransaction,
        gateTxn: AppCallTxn,
        votes: Array<u64>,
    ) {
        avm_sdk::logged_assert!(
            global::latest_timestamp() <= self.endTime.value(),
            "errPend"
        );
        avm_sdk::logged_assert!(
            !self.votes.exists(tx::sender()),
            "errAvot"
        );
        avm_sdk::logged_assert!(
            votes.len() <= 5 && votes.len() >= 1,
            "errIvot"
        );
        avm_sdk::logged_assert!(
            gate_check(
                gateTxn.group_index(),
                self.akitaDAO.value(),
                tx::sender(),
                self.gateID.value()
            ),
            "errFgte"
        );
        assert_plain_payment(mbrPayment);
        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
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

    #[avm_sdk::method(name = "vote")]
    pub fn vote(&self, mbrPayment: PaymentTransaction, votes: Array<u64>) {
        avm_sdk::logged_assert!(
            global::latest_timestamp() <= self.endTime.value(),
            "errPend"
        );
        avm_sdk::logged_assert!(
            !self.votes.exists(tx::sender()),
            "errAvot"
        );
        avm_sdk::logged_assert!(
            votes.len() <= 5 && votes.len() >= 1,
            "errIvot"
        );
        avm_sdk::logged_assert!(self.gateID.value() == 0, "errHgte");
        assert_plain_payment(mbrPayment);
        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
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

    #[avm_sdk::method(name = "hasVoted", readonly)]
    pub fn has_voted(&self, user: Address) -> bool {
        self.votes.exists(user)
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}
}
