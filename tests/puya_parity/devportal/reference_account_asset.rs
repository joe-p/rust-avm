#![no_std]

use puya_sdk::{Address, AssetId, assert, contract, method, template_var};

#[contract]
pub struct ReferenceAccountAsset;

#[contract]
impl ReferenceAccountAsset {
    #[method]
    pub fn get_asset_balance(&self) -> u64 {
        let account: Address = template_var("KNOWN_ACCOUNT");
        let asset: AssetId = template_var("KNOWN_ASSET");
        assert(account.is_opted_in_asset(asset));
        asset.balance(account)
    }

    #[method]
    pub fn get_asset_balance_with_arg(&self, account: Address, asset: AssetId) -> u64 {
        assert(account.is_opted_in_asset(asset));
        asset.balance(account)
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
