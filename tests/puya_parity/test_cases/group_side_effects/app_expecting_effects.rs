#![no_std]

use puya_sdk::gtxn::TransactionBase;
use puya_sdk::{Bytes, arc4, assert, global, gtxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct AppExpectingEffects;

#[puya_macros::contract]
impl AppExpectingEffects {
    #[puya_macros::method]
    pub fn create_group(
        &self,
        asset_create: gtxn::AssetConfigTransaction,
        app_create: gtxn::ApplicationCallTransaction,
    ) -> (u64, u64) {
        let asset_id = asset_create.created_asset().0;
        assert(asset_id != 0);
        assert(tx::gaid(asset_create.group_index()) == asset_id);

        let app_id = app_create.created_app().0;
        assert(app_id != 0);
        assert(tx::gaid(app_create.group_index()) == app_id);

        (asset_id, app_id)
    }

    #[puya_macros::method]
    pub fn log_group(&self, app_call: gtxn::ApplicationCallTransaction) {
        assert(
            app_call.app_args(0) == puya_sdk::arc4::method_selector(<GroupSideEffectsAppExpectingEffectsAbiMarker as GroupSideEffectsAppExpectingEffectsAbi>::some_value),
        );
        assert(app_call.num_logs() == 1);
        assert(
            arc4::from_log::<u64>(app_call.last_log())
                == (app_call.group_index() + 1) * global::group_size(),
        );
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait GroupSideEffectsAppExpectingEffectsAbi {
    #[puya_sdk::method(name = "some_value")]
    fn some_value(&self) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct GroupSideEffectsAppExpectingEffectsAbiMarker;
impl GroupSideEffectsAppExpectingEffectsAbi for GroupSideEffectsAppExpectingEffectsAbiMarker {}

