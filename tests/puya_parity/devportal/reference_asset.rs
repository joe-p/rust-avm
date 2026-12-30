#![no_std]

use puya_sdk::{AssetId, contract, method, template_var};

#[contract]
pub struct ReferenceAsset;

#[contract]
impl ReferenceAsset {
    #[method]
    pub fn get_asset_total_supply(&self) -> u64 {
        let asset: AssetId = template_var("KNOWN_ASSET");
        asset.total()
    }

    #[method]
    pub fn get_asset_total_supply_with_arg(&self, asset: AssetId) -> u64 {
        asset.total()
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
