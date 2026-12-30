//! Port of Akita's `PollFactory` (`smart_contracts/poll/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiPayment};
use avm_sdk::gtxn::{PaymentTransaction, Transaction};
use avm_sdk::{
    AppId, Arc4Create, Box, Bytes, GlobalState, OnCompletion, String, TxnType, global, itxn, tx,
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
    #[state(key = "child_contract_version")]
    childContractVersion: GlobalState<String>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key = "bc")]
    boxedContract: Box<Bytes>,
}

#[avm_sdk::contract(name = "PollFactory")]
impl PollFactory {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        version: String,
        childVersion: String,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
    ) {
        self.version.set(version);
        self.childContractVersion.set(childVersion);
        self.akitaDAO.set(akitaDAO);
        self.akitaDAOEscrow.set(akitaDAOEscrow);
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
                self.akitaDAO.value(),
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

    #[avm_sdk::method(name = "initBoxedContract")]
    pub fn init_boxed_contract(&self, version: String, size: u64) {
        let dao_wallet_id = get_akita_dao_wallet_id(self.akitaDAO.value());
        let authorized = if dao_wallet_id == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == AppId(dao_wallet_id).address()
        };
        avm_sdk::logged_assert!(authorized, "errNdao");
        self.childContractVersion.set(version);
        if !self.boxedContract.exists() {
            let _ = self.boxedContract.create(size);
        } else {
            self.boxedContract.resize(size);
        }
    }

    #[avm_sdk::method(name = "loadBoxedContract")]
    pub fn load_boxed_contract(&self, offset: u64, data: Bytes) {
        let expected_previous_calls = offset / 2032;
        let txn = Transaction::from_group_index(
            tx::group_index() - expected_previous_calls - 1,
        );
        avm_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == global::current_application_id()
                && txn.num_app_args() == 3
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0) == Bytes::from_slice(SEL_FACTORY_INIT_BOXED)
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        avm_sdk::logged_assert!(self.boxedContract.exists(), "errCnst");
        self.boxedContract.replace(offset, data);
    }

    #[avm_sdk::method(name = "deleteBoxedContract")]
    pub fn delete_boxed_contract(&self) {
        avm_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        let _ = self.boxedContract.delete();
    }

    #[avm_sdk::method(name = "optIn")]
    pub fn opt_in(&self, payment: PaymentTransaction, asset: u64) {
        let escrow = self.akitaDAOEscrow.value();
        let escrow_address = AppId(escrow.app).address();
        let count = split_opt_in_count(escrow_address, asset);
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        avm_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(avm_sdk::AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();

        if count > 0 && escrow.name.len() > 0 {
            let _ = opt_akita_escrow_in_and_send(self.akitaDAO.value(), escrow, asset, 0);
        }
    }

    #[avm_sdk::method(name = "optInCost", readonly)]
    pub fn opt_in_cost(&self, asset: u64) -> u64 {
        let escrow = self.akitaDAOEscrow.value();
        let count = split_opt_in_count(AppId(escrow.app).address(), asset);
        global::asset_opt_in_min_balance() * (1 + count)
    }

    #[avm_sdk::method(name = "updateAkitaDAOEscrow")]
    pub fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        avm_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        avm_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        let plugins = get_plugin_app_list(self.akitaDAO.value());
        avm_sdk::logged_assert!(
            global::caller_application_id().0 == plugins.update,
            "errIupg"
        );
        self.version.set(newVersion);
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
