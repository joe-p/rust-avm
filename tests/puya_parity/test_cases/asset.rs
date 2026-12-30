#![no_std]

use puya_sdk::{
    AssetId, Bytes, GlobalState, TxnType, assert, contract, global, init, itxn, tx,
};

#[contract]
pub struct Reference {
    asa: GlobalState<AssetId>,
}

#[contract]
impl Reference {
    #[init]
    pub fn init(&mut self) {
        self.asa.set(AssetId(0));
    }

    pub fn approval_program(&mut self) -> bool {
        assert(AssetId(1).to_bool() == AssetId(2).to_bool());
        if tx::num_app_args() == 1 {
            if tx::app_arg(0) == Bytes::from_str("opt_in") {
                let asset = tx::assets(0);
                self.opt_into_asset(asset);
            } else if tx::app_arg(0) == Bytes::from_str("is_opted_in") {
                let asset = tx::assets(0);
                self.is_opted_asset(asset);
            } else {
                assert(false);
            }
        }
        true
    }

    fn opt_into_asset(&mut self, asset: AssetId) {
        assert(tx::sender() == global::creator_address());
        assert(!self.asa.value().to_bool());
        self.asa.set(asset);

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_fee(0);
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_xfer_asset(asset);
        itxn::submit();
    }

    fn is_opted_asset(&self, asset: AssetId) {
        assert(self.asa.value() == asset);
        assert(asset.total() == 10_000_000);
        assert(asset.decimals() == 0);
        assert(!asset.default_frozen());
        assert(asset.unit_name() == Bytes::from_str("a"));
        assert(asset.name() == Bytes::from_str("asset a"));
        assert(asset.url() == Bytes::empty());
        assert(asset.metadata_hash() == Bytes::bzero(32));
        assert(asset.manager() == global::zero_address());
        assert(asset.reserve() == global::zero_address());
        assert(asset.freeze() == global::zero_address());
        assert(asset.clawback() == global::zero_address());
        assert(asset.creator() == global::creator_address());
        assert(global::current_application_address().is_opted_in_asset(asset));
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
