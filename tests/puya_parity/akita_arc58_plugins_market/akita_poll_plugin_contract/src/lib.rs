//! Port of Akita's `PollPluginContract`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/poll/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::Arc4Codec;
use avm_sdk::{Address, AppId, Array, Bytes, GlobalState, String, tx};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "PollPluginContract",
    state_totals(global_bytes = 1, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
pub struct PollPluginContract {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
    #[state(key = "poll_factory")]
    factory: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "PollPluginContract")]
impl PollPluginContract {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, factory: u64, akitaDAO: u64) {
        self.version.set(version);
        self.factory.set(AppId(factory));
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    pub fn new(
        &self,
        wallet: u64,
        rekeyBack: bool,
        poll_type: u8,
        endTime: u64,
        maxSelected: u64,
        question: String,
        options: Array<String>,
        gateID: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(AppId(wallet));
        let factory = self.factory.value();

        let amount: u64 = app_call_ret::<_, u64>(
            false,
            Address::zero(),
            factory,
            false,
            Address::zero(),
            SEL_POLL_FACTORY_NEW_POLL_COST,
            (),
        );

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = factory.address();
        emit_payment(true, sender, receiver, amount);
        emit_app_call(
            false,
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_POLL_FACTORY_NEW,
            (poll_type, endTime, maxSelected, question, options, gateID),
        );
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn deleteBoxes(
        &self,
        wallet: u64,
        rekeyBack: bool,
        pollAppID: u64,
        addresses: Array<Address>,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        avm_sdk::logged_assert!(
            AppId(pollAppID).creator() == self.factory.value().address(),
            "errNplf"
        );
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(pollAppID),
            true,
            rekeyTo,
            SEL_POLL_DELETE_BOXES,
            (addresses,),
        );
    }

    #[avm_sdk::method]
    pub fn vote(
        &self,
        wallet: u64,
        rekeyBack: bool,
        pollAppID: u64,
        votes: Array<u64>,
        args: Array<Bytes>,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        avm_sdk::logged_assert!(
            AppId(pollAppID).creator() == self.factory.value().address(),
            "errNplf"
        );

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = AppId(pollAppID).address();

        if args.len() > 0 {
            let gate = akita_app_gate(self.akitaDAO.value());
            let gateID = app_global_u64_ignoring_existence(AppId(pollAppID), KEY_POLL_GATE_ID);
            emit_payment(true, sender, receiver, POLL_VOTES_MBR);
            emit_gate_call(
                false,
                true,
                sender,
                gate,
                SEL_GATE_MUST_CHECK,
                sender.as_bytes(),
                gateID,
                args.arc4_encode(),
            );
            emit_app_call(
                false,
                true,
                sender,
                AppId(pollAppID),
                true,
                rekeyTo,
                SEL_POLL_GATED_VOTE,
                (votes,),
            );
            submit_inner();
        } else {
            emit_payment(true, sender, receiver, POLL_VOTES_MBR);
            emit_app_call(
                false,
                true,
                sender,
                AppId(pollAppID),
                true,
                rekeyTo,
                SEL_POLL_VOTE,
                (votes,),
            );
            submit_inner();
        }
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.value()).address(),
            "errNdao"
        );
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
