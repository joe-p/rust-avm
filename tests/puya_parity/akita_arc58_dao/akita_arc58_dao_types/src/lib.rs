//! Port of Akita's `AkitaDAOTypes` (`smart_contracts/arc58/dao/types.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AkitaDAOTypes",
    state_totals(global_bytes = 0, global_uints = 0, local_bytes = 0, local_uints = 0)
)]
pub struct AkitaDAOTypes {}

#[avm_sdk::contract(name = "AkitaDAOTypes")]
impl AkitaDAOTypes {
    #[avm_sdk::method(name = "proposalUpgradeAppShape", readonly)]
    pub fn proposal_upgrade_app_shape(&self, shape: ProposalUpgradeApp) -> ProposalUpgradeApp {
        shape
    }

    #[avm_sdk::method(name = "proposalAddPluginShape", readonly)]
    pub fn proposal_add_plugin_shape(&self, shape: ProposalAddPlugin) -> ProposalAddPlugin {
        shape
    }

    #[avm_sdk::method(name = "proposalAddNamedPluginShape", readonly)]
    pub fn proposal_add_named_plugin_shape(
        &self,
        shape: ProposalAddNamedPlugin,
    ) -> ProposalAddNamedPlugin {
        shape
    }

    #[avm_sdk::method(name = "proposalRemovePluginShape", readonly)]
    pub fn proposal_remove_plugin_shape(&self, shape: ProposalRemovePlugin) -> ProposalRemovePlugin {
        shape
    }

    #[avm_sdk::method(name = "proposalRemoveNamedPluginShape", readonly)]
    pub fn proposal_remove_named_plugin_shape(
        &self,
        shape: ProposalRemoveNamedPlugin,
    ) -> ProposalRemoveNamedPlugin {
        shape
    }

    #[avm_sdk::method(name = "proposalExecutePluginShape", readonly)]
    pub fn proposal_execute_plugin_shape(
        &self,
        shape: ProposalExecutePlugin,
    ) -> ProposalExecutePlugin {
        shape
    }

    #[avm_sdk::method(name = "proposalExecuteNamedPluginShape", readonly)]
    pub fn proposal_execute_named_plugin_shape(
        &self,
        shape: ProposalExecuteNamedPlugin,
    ) -> ProposalExecuteNamedPlugin {
        shape
    }

    #[avm_sdk::method(name = "proposalRemoveExecutePluginShape", readonly)]
    pub fn proposal_remove_execute_plugin_shape(
        &self,
        shape: ProposalRemoveExecutePlugin,
    ) -> ProposalRemoveExecutePlugin {
        shape
    }

    #[avm_sdk::method(name = "proposalAddAllowancesShape", readonly)]
    pub fn proposal_add_allowances_shape(
        &self,
        shape: ProposalAddAllowances,
    ) -> ProposalAddAllowances {
        shape
    }

    #[avm_sdk::method(name = "proposalRemoveAllowancesShape", readonly)]
    pub fn proposal_remove_allowances_shape(
        &self,
        shape: ProposalRemoveAllowances,
    ) -> ProposalRemoveAllowances {
        shape
    }

    #[avm_sdk::method(name = "proposalNewEscrowShape", readonly)]
    pub fn proposal_new_escrow_shape(&self, shape: ProposalNewEscrow) -> ProposalNewEscrow {
        shape
    }

    #[avm_sdk::method(name = "proposalToggleEscrowLockShape", readonly)]
    pub fn proposal_toggle_escrow_lock_shape(
        &self,
        shape: ProposalToggleEscrowLock,
    ) -> ProposalToggleEscrowLock {
        shape
    }

    #[avm_sdk::method(name = "proposalUpdateFieldShape", readonly)]
    pub fn proposal_update_field_shape(&self, shape: ProposalUpdateField) -> ProposalUpdateField {
        shape
    }

    #[avm_sdk::method(name = "proposalReclaimShape", readonly)]
    pub fn proposal_reclaim_shape(&self, shape: ProposalReclaim) -> ProposalReclaim {
        shape
    }

    #[avm_sdk::method(name = "proposalChangeAdminShape", readonly)]
    pub fn proposal_change_admin_shape(&self, shape: ProposalChangeAdmin) -> ProposalChangeAdmin {
        shape
    }

    #[avm_sdk::method(name = "proposalDeleteEscrowShape", readonly)]
    pub fn proposal_delete_escrow_shape(
        &self,
        shape: ProposalDeleteEscrow,
    ) -> ProposalDeleteEscrow {
        shape
    }
}
