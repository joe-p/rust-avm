//! Port of Akita's `GatePlugin` (`arc58/plugins/gate/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4;
use puya_sdk::{
    Address, AppId, Array, Arc4Codec, Bytes, GlobalState, String, TxnType, itxn, selector, tx,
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
fn GATE_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn GATE_REGISTER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::register)
}

pub type GateFilter = (u64, u64, u8);
pub type GateArgs = Array<Bytes>;

#[puya_sdk::contract(name = "GatePlugin")]
pub struct GatePlugin {
    version: GlobalState<String>,
    #[state(name = "akitaDAO")]
    akita_dao: GlobalState<AppId>,
}

#[puya_sdk::contract(name = "GatePlugin")]
impl GatePlugin {
    #[puya_sdk::method(create = "require")]
    pub fn create(&self, akitaDAO: AppId, version: String) {
        self.version.set(version);
        self.akita_dao.set(akitaDAO);
    }

    #[puya_sdk::method]
    pub fn register(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        filters: Array<GateFilter>,
        args: GateArgs,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        let gate = AppId(akita_app_list_u64(self.akita_dao.value(), 5));

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(gate);
        itxn::field_application_args(GATE_COST());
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
        itxn::field_application_args(GATE_REGISTER());
        itxn::field_application_args(filters.arc4_encode());
        itxn::field_application_args(args.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        arc4::abi_return::<u64>()
    }

    #[puya_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: AppId) {
        puya_sdk::logged_assert!(
            tx::sender() == akita_dao_wallet(self.akita_dao.value()).address(),
            "errNdao"
        );
        self.akita_dao.set(akitaDAO);
    }

    #[puya_sdk::method]
    pub fn opUp(&self) {}
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait GateAbi {
    #[puya_sdk::method(name = "cost")]
    fn cost(&self, arg0: puya_sdk::DynamicArray<(u64, u64, u8)>, arg1: puya_sdk::DynamicArray<puya_sdk::Bytes>) -> u64;
    #[puya_sdk::method(name = "register")]
    fn register(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::DynamicArray<(u64, u64, u8)>, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct GateAbiMarker;
impl GateAbi for GateAbiMarker {}

