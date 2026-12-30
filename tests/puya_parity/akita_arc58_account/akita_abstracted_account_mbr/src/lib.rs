//! Port of Akita's `AbstractedAccountMBR` (`arc58/account/mbr.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::AbiCall;
use avm_sdk::{AppId, DynamicArray, String, global};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AbstractedAccountMBR",
    state_totals(global_bytes = 0, global_uints = 0, local_bytes = 0, local_uints = 0)
)]
pub struct AbstractedAccountMBR {}

#[avm_sdk::contract(name = "AbstractedAccountMBR")]
impl AbstractedAccountMBR {
    #[avm_sdk::method(name = "mbr", readonly)]
    pub fn mbr(
        &self,
        appId: u64,
        escrow: String,
        methodCount: u64,
        plugin: String,
        groups: u64,
    ) -> AbstractAccountBoxMBRData {
        let escrows = escrows_mbr(escrow) + escrow_refs_mbr(escrow);

        let mut names = DynamicArray::<String>::new();
        names.push(escrow);
        let escrow_infos: DynamicArray<EscrowInfo> =
            AbiCall::new(AppId(appId), SELECTOR_GET_ESCROWS)
                .args((names,))
                .submit_ret::<DynamicArray<EscrowInfo>>();
        let first = escrow_infos.get(0);

        AbstractAccountBoxMBRData {
            plugins: plugins_mbr(escrow, methodCount),
            namedPlugins: named_plugins_mbr(plugin, escrow),
            escrows,
            allowances: allowances_mbr(escrow),
            domainKeys: domain_keys_mbr(plugin),
            executions: executions_mbr(groups),
            escrowExists: first.address != global::zero_address(),
            newEscrowMintCost: NEW_COST_FOR_ARC58
                + global::min_balance()
                + ARC58_WALLET_IDS_BY_ACCOUNTS_MBR
                + escrows,
        }
    }
}
