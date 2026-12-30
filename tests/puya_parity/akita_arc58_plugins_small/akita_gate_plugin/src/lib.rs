//! Port of Akita's `GatePlugin` (`arc58/plugins/gate/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::{
    Address, AppId, Array, Arc4Codec, Bytes, GlobalState, String, TxnType, itxn, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const GATE_COST: &[u8; 4] = selector!("cost((uint64,uint64,uint8)[],byte[][])uint64");
const GATE_REGISTER: &[u8; 4] =
    selector!("register(pay,(uint64,uint64,uint8)[],byte[][])uint64");

pub type GateFilter = (u64, u64, u8);
pub type GateArgs = Array<Bytes>;

#[avm_sdk::contract(name = "GatePlugin")]
pub struct GatePlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "GatePlugin")]
impl GatePlugin {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, akitaDAO: AppId, version: String) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn register(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        filters: Array<GateFilter>,
        args: GateArgs,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        let gate = AppId(akita_app_list_u64(self.akitaDAO.value(), 5));

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(gate);
        itxn::field_application_args(Bytes::from_slice(GATE_COST));
        itxn::field_application_args(filters.arc4_encode());
        itxn::field_application_args(args.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        let amount = arc4::abi_return::<u64>();

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(sender);
        itxn::field_receiver(gate.address());
        itxn::field_amount(amount);
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(gate);
        itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
        itxn::field_application_args(Bytes::from_slice(GATE_REGISTER));
        itxn::field_application_args(filters.arc4_encode());
        itxn::field_application_args(args.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        arc4::abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: AppId) {
        avm_sdk::logged_assert!(
            tx::sender() == akita_dao_wallet(self.akitaDAO.value()).address(),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
