//! Port of Akita's `Arc58AgentRevoker` (`arc58/account/agent-revoker.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{Address, AppId, Bytes, String, TxnType, itxn};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "Arc58AgentRevoker",
)]
pub struct Arc58AgentRevoker {}

#[puya_sdk::contract(name = "Arc58AgentRevoker")]
impl Arc58AgentRevoker {
    #[puya_sdk::method(name = "revokePlugin")]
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
