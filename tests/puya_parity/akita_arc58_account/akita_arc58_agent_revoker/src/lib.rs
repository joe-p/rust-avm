//! Port of Akita's `Arc58AgentRevoker` (`arc58/account/agent-revoker.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::{Address, AppId, Bytes, String, TxnType, itxn};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Arc58AgentRevoker",
    state_totals(global_bytes = 0, global_uints = 0, local_bytes = 0, local_uints = 0)
)]
pub struct Arc58AgentRevoker {}

#[avm_sdk::contract(name = "Arc58AgentRevoker")]
impl Arc58AgentRevoker {
    #[avm_sdk::method(name = "revokePlugin")]
    pub fn revokePlugin(&self, wallet: u64, plugin: u64, caller: Address, escrow: String) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(wallet));
        itxn::field_application_args(Bytes::from_slice(SELECTOR_REMOVE_PLUGIN));
        arg(plugin);
        arg(caller);
        arg(escrow);
        itxn::field_fee(0);
        itxn::submit();
    }
}
