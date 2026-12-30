//! Port of Akita's `PollFactory` (`smart_contracts/poll/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiPayment};
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    AppId, Arc4Create, Bytes, OnCompletion, String, TxnType, global, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

avm_sdk::compile_contract!(pub struct Poll = "poll");

#[avm_sdk::contract(
    name = "PollFactory",
    state_totals(global_bytes = 56, global_uints = 8, local_bytes = 0, local_uints = 0)
)]
pub struct PollFactory {
    // Factory state (`childContractVersion`, `boxedContract`) and fee-generator/base state
    // come from the `FactoryState` / `FeeGeneratorState` / `AkitaBaseState` traits.
}

impl AkitaBaseState for PollFactory {}
impl FeeGeneratorState for PollFactory {}
impl FactoryState for PollFactory {}

#[avm_sdk::contract(
    name = "PollFactory",
    interfaces = [FactoryBase],
    method_order = "explicit_first"
)]
impl PollFactory {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        version: String,
        childVersion: String,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
    ) {
        self.version().set(version);
        self.childContractVersion().set(childVersion);
        self.akitaDAO().set(akitaDAO);
        self.akitaDAOEscrow().set(akitaDAOEscrow);
    }

    #[avm_sdk::method(name = "new")]
    pub fn new_poll(
        &self,
        payment: PaymentTransaction,
        r#type: arc4::UInt8,
        endTime: u64,
        maxSelected: u64,
        question: String,
        options: avm_sdk::Array<String>,
        gateID: u64,
    ) -> u64 {
        let cost = self.new_poll_cost();
        assert_plain_payment(payment);
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
            payment.amount() == cost + sponsor_cost(payment.sender(), tx::sender()),
            "errIpay"
        );

        let mint = Arc4Create::new(&Poll::CONTRACT, Poll::METHOD_CREATE)
            .args((
                self.akitaDAO().value(),
                r#type,
                endTime,
                maxSelected,
                FunderInfo {
                    account: tx::sender(),
                    amount: cost,
                },
                question,
                options,
                gateID,
            ))
            .submit_created();

        record_payer(
            Bytes::from_u64(mint.0),
            payment.sender(),
            tx::sender(),
        );

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(AppId(mint.0).address());
        itxn::field_amount(global::min_balance());
        itxn::field_fee(0);
        itxn::submit();

        mint.0
    }

    #[avm_sdk::method(name = "deletePoll")]
    pub fn delete_poll(&self, appId: u64) {
        avm_sdk::logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNapl"
        );

        let funder = get_funder(appId);
        let author = funder.account;
        let deposit = funder.amount;

        let balance_before = global::current_application_address().balance();
        let min_before = global::current_application_address().min_balance();

        let (receiver, amount) = release_deposit(Bytes::from_u64(appId), author, deposit);

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_id(AppId(appId));
        itxn::field_application_args(Bytes::from_slice(SEL_POLL_DELETE));
        itxn::field_fee(0);
        itxn::submit();

        if global::current_application_address().balance() == balance_before {
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(receiver);
            itxn::field_amount(amount);
            itxn::field_fee(0);
            itxn::submit();
        } else {
            let refund = released_refund(amount, balance_before, min_before, 0);
            if refund > 0 {
                AbiPayment::new(receiver, refund).submit();
            }
        }
    }

    #[avm_sdk::method(name = "newPollCost", readonly)]
    pub fn new_poll_cost(&self) -> u64 {
        program_pages_mbr(Poll::EXTRA_PROGRAM_PAGES)
            + GLOBAL_STATE_KEY_UINT_COST * Poll::GLOBAL_UINTS
            + GLOBAL_STATE_KEY_BYTES_COST * Poll::GLOBAL_BYTES
            + global::min_balance()
    }
}

avm_sdk::interface_stub_impl!(FactoryBase for PollFactory);
