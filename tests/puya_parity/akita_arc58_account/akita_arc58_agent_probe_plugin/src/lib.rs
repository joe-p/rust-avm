//! Port of Akita's `Arc58AgentProbePlugin` (`arc58/account/agent-probe.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{Address, String, TxnType};
use puya_sdk::{AppId, itxn};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "Arc58AgentProbePlugin",
)]
pub struct Arc58AgentProbePlugin {}

#[puya_sdk::contract(name = "Arc58AgentProbePlugin")]
impl Arc58AgentProbePlugin {
    #[puya_sdk::method(name = "allowed")]
    pub fn allowed(&self, wallet: u64, rekeyBack: bool) {
        let spendingAccount = get_spending_account(wallet);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(spendingAccount);
        itxn::field_receiver(spendingAccount);
        itxn::field_amount(0);
        itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method(name = "forbidden")]
    pub fn forbidden(&self, wallet: u64, rekeyBack: bool) {
        let spendingAccount = get_spending_account(wallet);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(spendingAccount);
        itxn::field_receiver(spendingAccount);
        itxn::field_amount(0);
        itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method(name = "removeGrant")]
    pub fn removeGrant(
        &self,
        wallet: u64,
        rekeyBack: bool,
        plugin: u64,
        caller: Address,
        escrow: String,
    ) {
        let spendingAccount = get_spending_account(wallet);
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(wallet));
        itxn::field_sender(spendingAccount);
        itxn::field_application_args(puya_sdk::Bytes::from_slice(SELECTOR_REMOVE_PLUGIN));
        arg(plugin);
        arg(caller);
        arg(escrow);
        itxn::field_rekey_to(rekey_address(rekeyBack, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }
}
