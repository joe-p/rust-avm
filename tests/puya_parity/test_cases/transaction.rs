#![no_std]

use puya_sdk::gtxn::{
    ApplicationCallTransaction, AssetConfigTransaction, AssetFreezeTransaction,
    AssetTransferTransaction, KeyRegistrationTransaction, PaymentTransaction, Transaction,
    TransactionBase,
};
use puya_sdk::{Bytes, assert, contract, global, method};

#[contract]
pub struct TransactionContract;

#[contract]
impl TransactionContract {
    #[method(create = "require")]
    pub fn create(&self) {}

    fn common_checks(&self, txn: Transaction) {
        assert(txn.txn_id().to_bool());
        assert(txn.sender() == global::creator_address());
        assert(txn.fee() != 0);
        assert(txn.type_enum() != 0);
        assert(txn.type_bytes().to_bool());
        assert(txn.note() == Bytes::empty());
        assert(txn.group_index() == 0);
        assert(txn.first_valid() != 0);
        assert(txn.last_valid() != 0);
        assert(txn.lease().to_bool());
        assert(txn.rekey_to() == global::zero_address());
    }

    #[method]
    pub fn pay(&self, txn: PaymentTransaction) {
        self.common_checks(Transaction(txn.index()));
        assert(txn.receiver() == global::current_application_address());
        assert(txn.amount() > 1000);
        assert(txn.close_remainder_to() == global::zero_address());
    }

    #[method]
    pub fn key(&self, txn: KeyRegistrationTransaction) {
        self.common_checks(Transaction(txn.index()));
        assert(txn.vote_key().to_bool());
        assert(txn.selection_key().to_bool());
        assert(txn.vote_key_dilution() != 0);
        assert(txn.vote_first() != 0);
        assert(txn.vote_last() != 0);
        assert(txn.non_participation());
        assert(txn.state_proof_key().to_bool());
    }

    #[method]
    pub fn asset_config(&self, txn: AssetConfigTransaction) {
        self.common_checks(Transaction(txn.index()));
        assert(txn.config_asset().to_bool());
        assert(txn.total() != 0);
        assert(txn.decimals() != 0);
        assert(txn.default_frozen());
        assert(txn.unit_name().to_bool());
        assert(txn.asset_name().to_bool());
        assert(txn.url().to_bool());
        assert(txn.metadata_hash().to_bool());
        assert(txn.manager().to_bool());
        assert(txn.reserve().to_bool());
        assert(txn.freeze().to_bool());
        assert(txn.clawback().to_bool());
    }

    #[method]
    pub fn asset_transfer(&self, txn: AssetTransferTransaction) {
        self.common_checks(Transaction(txn.index()));
        assert(txn.xfer_asset().to_bool());
        assert(txn.asset_amount() != 0);
        assert(txn.asset_sender().to_bool());
        assert(txn.asset_receiver().to_bool());
        assert(txn.asset_close_to().to_bool());
    }

    #[method]
    pub fn asset_freeze(&self, txn: AssetFreezeTransaction) {
        self.common_checks(Transaction(txn.index()));
        assert(txn.freeze_asset().to_bool());
        assert(txn.freeze_account().to_bool());
        assert(txn.frozen());
    }

    #[method]
    pub fn application_call(&self, txn: ApplicationCallTransaction) {
        self.common_checks(Transaction(txn.index()));
        assert(txn.app_id().to_bool());
        assert(txn.on_completion() != 0);
        assert(txn.num_app_args() != 0);
        assert(txn.num_accounts() != 0);
        assert(txn.approval_program().to_bool());
        assert(txn.clear_state_program().to_bool());
        assert(txn.num_assets() != 0);
        assert(txn.num_apps() != 0);
        assert(txn.global_num_uint() != 0);
        assert(txn.global_num_bytes() != 0);
        assert(txn.local_num_uint() != 0);
        assert(txn.local_num_bytes() != 0);
        assert(txn.extra_program_pages() != 0);
        assert(txn.last_log().to_bool());
        assert(txn.num_approval_program_pages() != 0);
        assert(txn.num_clear_state_program_pages() != 0);
        assert(txn.app_args(0).to_bool());
        assert(txn.accounts(0).to_bool());
        assert(txn.assets(0).to_bool());
        assert(txn.apps(0).to_bool());
        assert(txn.approval_program_pages(0).to_bool());
        assert(txn.clear_state_program_pages(0).to_bool());
    }

    #[method]
    pub fn multiple_txns(
        &self,
        txn1: ApplicationCallTransaction,
        txn2: ApplicationCallTransaction,
        txn3: ApplicationCallTransaction,
    ) {
        assert(TransactionBase::group_index(txn1) == 0);
        assert(TransactionBase::group_index(txn2) == 1);
        assert(TransactionBase::group_index(txn3) == 2);
    }

    #[method]
    pub fn any_txn(&self, txn1: Transaction, txn2: Transaction, txn3: Transaction) {
        assert(txn1.group_index() == 0);
        assert(txn2.group_index() == 1);
        assert(txn3.group_index() == 2);
    }

    #[method]
    pub fn group_init(&self, txn1: Transaction, txn2: Transaction, txn3: Transaction) {
        let t1 = Transaction(txn1.group_index());
        assert(txn1.txn_id() == t1.txn_id());
        let t2 = Transaction(txn2.group_index());
        assert(txn2.txn_id() == t2.txn_id());
        let t3 = Transaction(txn3.group_index());
        assert(txn3.txn_id() == t3.txn_id());
        assert(txn1.txn_id() == Transaction(0).txn_id());
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
