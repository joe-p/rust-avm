#![no_std]

use puya_sdk::{Address, AppId, AssetId, GlobalState, ImmutableArray, contract, method};

#[contract]
pub struct ReferenceReturn {
    pub acc: GlobalState<Address>,
    pub app: GlobalState<AppId>,
    pub asset: GlobalState<AssetId>,
    pub apps: GlobalState<ImmutableArray<AppId>>,
    pub assets: GlobalState<ImmutableArray<AssetId>>,
    pub accs: GlobalState<ImmutableArray<Address>>,
}

#[contract]
impl ReferenceReturn {
    #[method]
    pub fn acc_ret(&self, acc: Address) -> Address {
        acc
    }

    #[method]
    pub fn asset_ret(&self, asset: AssetId) -> AssetId {
        asset
    }

    #[method]
    pub fn app_ret(&self, app: AppId) -> AppId {
        app
    }

    #[method]
    pub fn store(&self, acc: Address, app: AppId, asset: AssetId) {
        self.acc.set(acc);
        self.app.set(app);
        self.asset.set(asset);
    }

    #[method]
    pub fn store_apps(&self, apps: ImmutableArray<AppId>) {
        self.apps.set(apps);
    }

    #[method]
    pub fn return_apps(&self) -> ImmutableArray<AppId> {
        self.apps.get()
    }

    #[method]
    pub fn store_assets(&self, assets: ImmutableArray<AssetId>) {
        self.assets.set(assets);
    }

    #[method]
    pub fn return_assets(&self) -> ImmutableArray<AssetId> {
        self.assets.get()
    }

    #[method]
    pub fn store_accs(&self, accs: ImmutableArray<Address>) {
        self.accs.set(accs);
    }

    #[method]
    pub fn return_accs(&self) -> ImmutableArray<Address> {
        self.accs.get()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
