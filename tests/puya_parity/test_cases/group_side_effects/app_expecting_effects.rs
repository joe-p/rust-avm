#![no_std]

use avm_sdk::gtxn::TransactionBase;
use avm_sdk::{Bytes, arc4, global, gtxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct AppExpectingEffects;

#[avm_macros::contract]
impl AppExpectingEffects {
    #[avm_macros::method]
    pub fn create_group(
        &self,
        asset_create: gtxn::AssetConfigTransaction,
        app_create: gtxn::ApplicationCallTransaction,
    ) -> (u64, u64) {
        let asset_id = asset_create.created_asset().0;
        avm_sdk::assert(asset_id != 0);
        avm_sdk::assert(tx::gaid(asset_create.group_index()) == asset_id);

        let app_id = app_create.created_app().0;
        avm_sdk::assert(app_id != 0);
        avm_sdk::assert(tx::gaid(app_create.group_index()) == app_id);

        (asset_id, app_id)
    }

    #[avm_macros::method]
    pub fn log_group(&self, app_call: gtxn::ApplicationCallTransaction) {
        avm_sdk::assert(
            app_call.app_args(0) == Bytes::from_slice(avm_macros::selector!("some_value()uint64")),
        );
        avm_sdk::assert(app_call.num_logs() == 1);
        avm_sdk::assert(
            arc4::from_log::<u64>(app_call.last_log())
                == (app_call.group_index() + 1) * global::group_size(),
        );
    }
}
