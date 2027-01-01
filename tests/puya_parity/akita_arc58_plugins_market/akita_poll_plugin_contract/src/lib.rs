//! Port of Akita's `PollPluginContract`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/poll/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::Arc4Codec;
use puya_sdk::{Address, AppId, Array, Bytes, GlobalState, String, TxnType, intrinsics, itxn, tx};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "PollPluginContract",
)]
pub struct PollPluginContract {
    #[state(key = "poll_factory")]
    factory: GlobalState<AppId>,
}

impl AkitaBaseState for PollPluginContract {}

#[puya_sdk::contract(
    name = "PollPluginContract",
)]
impl PollPluginContract {
    fn assert_poll_creator(&self, poll_app_id: AppId) {
        puya_sdk::logged_assert!(
            poll_app_id.creator() == self.factory.value().address(),
            "errNplf"
        );
    }
    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, factory: u64, akitaDAO: u64) {
        self.version().set(version);
        self.factory.set(AppId(factory));
        self.akita_dao().set(AppId(akitaDAO));
    }

    #[puya_sdk::method]
    pub fn new(
        &self,
        wallet: u64,
        rekeyBack: bool,
        r#type: u8,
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
            SEL_POLL_FACTORY_NEW_POLL_COST(),
            (),
        );

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = factory.address();
        emit_payment(true, sender, receiver, amount);
        intrinsics::itxn_next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(factory);
        itxn::field_sender(sender);
        itxn::field_rekey_to(rekeyTo);
        itxn::field_application_args(SEL_POLL_FACTORY_NEW());
        // Pass through the already-router-validated ABI argument bytes verbatim.
        itxn::field_application_args(tx::application_args(3));
        itxn::field_application_args(tx::application_args(4));
        itxn::field_application_args(tx::application_args(5));
        itxn::field_application_args(tx::application_args(6));
        itxn::field_application_args(tx::application_args(7));
        itxn::field_application_args(tx::application_args(8));
        itxn::field_fee(0);
        submit_inner();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
    pub fn deleteBoxes(
        &self,
        wallet: u64,
        rekeyBack: bool,
        pollAppID: u64,
        addresses: Array<Address>,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assert_poll_creator(AppId(pollAppID));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(pollAppID),
            true,
            rekeyTo,
            SEL_POLL_DELETE_BOXES(),
            (addresses,),
        );
    }

    #[puya_sdk::method]
    pub fn vote(
        &self,
        wallet: u64,
        rekeyBack: bool,
        pollAppID: u64,
        votes: Array<u64>,
        args: Array<Bytes>,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assert_poll_creator(AppId(pollAppID));

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = AppId(pollAppID).address();

        if args.len() > 0 {
            let gate = akita_app_gate(self.akita_dao().value());
            let gateID = app_global_u64_ignoring_existence(AppId(pollAppID), KEY_POLL_GATE_ID);
            emit_payment(true, sender, receiver, POLL_VOTES_MBR);
            emit_gate_call(
                false,
                true,
                sender,
                gate,
                SEL_GATE_MUST_CHECK(),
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
                SEL_POLL_GATED_VOTE(),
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
                SEL_POLL_VOTE(),
                (votes,),
            );
            submit_inner();
        }
    }

}

impl AkitaBase for PollPluginContract {}
