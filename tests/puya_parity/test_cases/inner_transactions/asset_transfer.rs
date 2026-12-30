#![no_std]

use puya_sdk::{Bytes, TxnType, global, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct CreateAndTransferContract;

#[puya_macros::contract]
impl CreateAndTransferContract {
    #[puya_macros::method]
    pub fn create_and_transfer(&self) {
        let app_addr = global::current_application_address();
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset_total(1000);
        itxn::field_config_asset_name(Bytes::from_str("test"));
        itxn::field_config_asset_unit_name(Bytes::from_str("TST"));
        itxn::field_config_asset_decimals(0);
        itxn::field_config_asset_manager(app_addr);
        itxn::field_config_asset_clawback(app_addr);
        itxn::field_fee(0);
        itxn::submit();
        let new_asset = itxn::created_asset_id();

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_asset_sender(new_asset.creator());
        itxn::field_asset_receiver(app_addr);
        itxn::field_asset_amount(1000);
        itxn::field_xfer_asset(new_asset);
        itxn::field_fee(0);
        itxn::submit();
    }
}
