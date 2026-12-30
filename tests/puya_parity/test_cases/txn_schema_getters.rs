#![no_std]

use puya_sdk::gtxn::{AppCallTxn, AssetConfigTxn, AssetFreezeTxn, KeyRegTxn, Transaction};
use puya_sdk::{assert, contract, global, tx};

#[contract(avm_version = 12)]
pub struct TxnSchemaGetters;

#[contract]
impl TxnSchemaGetters {
    #[puya_sdk::method]
    pub fn schema(&self) {
        assert(tx::global_num_uint() != 0);
        assert(tx::global_num_byte_slice() != 0);
        assert(tx::local_num_uint() != 0);
        assert(tx::local_num_byte_slice() != 0);
    }

    #[puya_sdk::method]
    pub fn current_fields(&self) {
        assert(tx::first_valid_time() != 0);
        assert(tx::type_bytes().to_bool());
        assert(tx::num_applications() != 0);
        assert(tx::application_args(0).to_bool());
        assert(tx::vote_pk() != tx::sender().as_bytes());
        assert(tx::selection_pk() != tx::sender().as_bytes());
        assert(tx::vote_first() != 0);
        assert(tx::vote_last() != 0);
        assert(tx::vote_key_dilution() != 0);
        assert(tx::asset_sender().to_bool());
        assert(tx::asset_close_to().to_bool());
        assert(tx::approval_program().to_bool());
        assert(tx::clear_state_program().to_bool());
        assert(tx::config_asset().to_bool());
        assert(tx::config_asset_total() != 0);
        assert(tx::config_asset_decimals() != 0);
        assert(tx::config_asset_default_frozen());
        assert(tx::config_asset_unit_name().to_bool());
        assert(tx::config_asset_name().to_bool());
        assert(tx::config_asset_url().to_bool());
        assert(tx::config_asset_metadata_hash().to_bool());
        assert(tx::config_asset_manager().to_bool());
        assert(tx::config_asset_reserve().to_bool());
        assert(tx::config_asset_freeze().to_bool());
        assert(tx::config_asset_clawback().to_bool());
        assert(tx::freeze_asset().to_bool());
        assert(tx::freeze_asset_account().to_bool());
        assert(tx::freeze_asset_frozen());
        assert(tx::extra_program_pages() != 0);
        assert(tx::nonparticipation());
        assert(tx::num_logs() != 0);
        assert(tx::created_asset_id().to_bool());
        assert(tx::created_application_id().to_bool());
        assert(tx::last_log().to_bool());
        assert(tx::state_proof_pk() != tx::approval_program());
        assert(tx::num_approval_program_pages() != 0);
        assert(tx::num_clear_state_program_pages() != 0);
        assert(tx::reject_version() != 0);
    }

    #[puya_sdk::method]
    pub fn group_txn(&self, txn: Transaction) {
        assert(txn.amount() != 0);
        assert(txn.receiver().to_bool());
        assert(txn.close_remainder_to().to_bool());
        assert(txn.vote_pk() != txn.approval_program());
        assert(txn.vote_key() != txn.approval_program());
        assert(txn.selection_pk() != txn.approval_program());
        assert(txn.selection_key() != txn.approval_program());
        assert(txn.vote_first() != 0);
        assert(txn.vote_last() != 0);
        assert(txn.vote_key_dilution() != 0);
        assert(txn.nonparticipation());
        assert(txn.non_participation());
        assert(txn.state_proof_pk() != txn.approval_program());
        assert(txn.state_proof_key() != txn.approval_program());
        assert(txn.config_asset().to_bool());
        assert(txn.config_asset_total() != 0);
        assert(txn.total() != 0);
        assert(txn.config_asset_decimals() != 0);
        assert(txn.decimals() != 0);
        assert(txn.config_asset_default_frozen());
        assert(txn.default_frozen());
        assert(txn.config_asset_unit_name().to_bool());
        assert(txn.unit_name().to_bool());
        assert(txn.config_asset_name().to_bool());
        assert(txn.asset_name().to_bool());
        assert(txn.config_asset_url().to_bool());
        assert(txn.url().to_bool());
        assert(txn.config_asset_metadata_hash().to_bool());
        assert(txn.metadata_hash().to_bool());
        assert(txn.config_asset_manager().to_bool());
        assert(txn.manager().to_bool());
        assert(txn.config_asset_reserve().to_bool());
        assert(txn.reserve().to_bool());
        assert(txn.config_asset_freeze().to_bool());
        assert(txn.freeze().to_bool());
        assert(txn.config_asset_clawback().to_bool());
        assert(txn.clawback().to_bool());
        assert(txn.xfer_asset().to_bool());
        assert(txn.asset_amount() != 0);
        assert(txn.asset_sender().to_bool());
        assert(txn.asset_receiver().to_bool());
        assert(txn.asset_close_to().to_bool());
        assert(txn.freeze_asset().to_bool());
        assert(txn.freeze_asset_account().to_bool());
        assert(txn.freeze_account().to_bool());
        assert(txn.freeze_asset_frozen());
        assert(txn.frozen());
        assert(txn.application_id() == global::current_application_id());
        assert(txn.app_id() == global::current_application_id());
        assert(txn.on_completion() != 0);
        assert(txn.num_app_args() != 0);
        assert(txn.num_accounts() != 0);
        assert(txn.approval_program().to_bool());
        assert(txn.clear_state_program().to_bool());
        assert(txn.num_assets() != 0);
        assert(txn.num_applications() != 0);
        assert(txn.num_apps() != 0);
        assert(txn.global_num_uint() != 0);
        assert(txn.global_num_byte_slice() != 0);
        assert(txn.global_num_bytes() != 0);
        assert(txn.local_num_uint() != 0);
        assert(txn.local_num_byte_slice() != 0);
        assert(txn.local_num_bytes() != 0);
        assert(txn.extra_program_pages() != 0);
        assert(txn.last_log().to_bool());
        assert(txn.num_logs() != 0);
        assert(txn.created_asset_id().to_bool());
        assert(txn.created_asset().to_bool());
        assert(txn.created_application_id().to_bool());
        assert(txn.created_app().to_bool());
        assert(txn.num_approval_program_pages() != 0);
        assert(txn.num_clear_state_program_pages() != 0);
        assert(txn.reject_version() != 0);
        assert(txn.app_args(0).to_bool());
        assert(txn.application_args(0).to_bool());
        assert(txn.accounts(0).to_bool());
        assert(txn.assets(0).to_bool());
        assert(txn.apps(0).to_bool());
        assert(txn.applications(0).to_bool());
        assert(txn.logs(0).to_bool());
        assert(txn.approval_program_pages(0).to_bool());
        assert(txn.clear_state_program_pages(0).to_bool());
    }

    #[puya_sdk::method]
    pub fn typed_aliases(
        &self,
        key: KeyRegTxn,
        acfg: AssetConfigTxn,
        afrz: AssetFreezeTxn,
        appl: AppCallTxn,
    ) {
        assert(key.vote_pk().to_bool());
        assert(key.selection_pk().to_bool());
        assert(key.nonparticipation());
        assert(key.state_proof_pk().to_bool());
        assert(acfg.created_asset_id().to_bool());
        assert(acfg.config_asset_total() != 0);
        assert(acfg.config_asset_decimals() != 0);
        assert(acfg.config_asset_default_frozen());
        assert(acfg.config_asset_unit_name().to_bool());
        assert(acfg.config_asset_name().to_bool());
        assert(acfg.config_asset_url().to_bool());
        assert(acfg.config_asset_metadata_hash().to_bool());
        assert(acfg.config_asset_manager().to_bool());
        assert(acfg.config_asset_reserve().to_bool());
        assert(acfg.config_asset_freeze().to_bool());
        assert(acfg.config_asset_clawback().to_bool());
        assert(afrz.freeze_asset_account().to_bool());
        assert(afrz.freeze_asset_frozen());
        assert(appl.application_id().to_bool());
        assert(appl.created_application_id().to_bool());
        assert(appl.num_applications() != 0);
        assert(appl.global_num_byte_slice() != 0);
        assert(appl.local_num_byte_slice() != 0);
        assert(appl.application_args(0).to_bool());
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
