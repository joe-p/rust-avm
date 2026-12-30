#![no_std]

use puya_sdk::{Address, AppId, AssetId, Bytes, LocalState, assert, global, tx};

#[puya_sdk::contract]
pub struct LocalStorage {
    local_int: LocalState<u64>,
    local_bytes: LocalState<Bytes>,
    local_bool: LocalState<bool>,
    local_asset: LocalState<AssetId>,
    local_application: LocalState<AppId>,
    local_account: LocalState<Address>,
}

fn read_local_int_plus_1(state: LocalState<u64>, account: Address) -> u64 {
    state.value(account) + 1
}

#[puya_sdk::contract]
impl LocalStorage {
    #[puya_sdk::method(allow_actions = ["OptIn"])]
    pub fn opt_in(&self) {
        let sender = tx::sender();
        self.local_int.set(sender, 10);
        self.local_bytes.set(sender, Bytes::from_slice(b"Hello"));
        self.local_bool.set(sender, true);
        self.local_asset.set(sender, AssetId(10));
        self.local_application.set(sender, AppId(10));
        self.local_account.set(sender, global::zero_address());
    }

    #[puya_sdk::method(resource_encoding = "index")]
    pub fn contains_local_data(&self, for_account: Address) -> bool {
        self.local_int.exists(for_account)
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn contains_local_data_example(&self, for_account: Address) -> bool {
        assert(self.local_int.exists(for_account));
        assert(self.local_bytes.exists(for_account));
        assert(self.local_bool.exists(for_account));
        assert(self.local_asset.exists(for_account));
        assert(self.local_application.exists(for_account));
        assert(self.local_account.exists(for_account));
        true
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn get_item_local_data(&self, for_account: Address) -> u64 {
        self.local_int.value(for_account)
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn get_local_data_with_default_int(&self, for_account: Address) -> u64 {
        self.local_int.get_or(for_account, 0)
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn maybe_local_data(&self, for_account: Address) -> (u64, bool) {
        let (mut result, exists) = self.local_int.maybe(for_account);
        if !exists {
            result = 0;
        }
        (result, exists)
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn get_item_local_data_example(&self, for_account: Address) -> bool {
        assert(self.local_int.value(for_account) == 10);
        assert(self.local_bytes.value(for_account) == Bytes::from_slice(b"Hello"));
        assert(self.local_bool.value(for_account));
        assert(self.local_asset.value(for_account) == AssetId(10));
        assert(self.local_application.value(for_account) == AppId(10));
        assert(self.local_account.value(for_account) == global::zero_address());
        true
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn get_local_data_with_default(&self, for_account: Address) -> bool {
        assert(self.local_int.get_or(for_account, 0) == 10);
        assert(
            self.local_bytes
                .get_or(for_account, Bytes::from_slice(b"Default Value"))
                == Bytes::from_slice(b"Hello"),
        );
        assert(self.local_bool.get_or(for_account, false));
        assert(self.local_asset.get_or(for_account, AssetId(0)) == AssetId(10));
        assert(self.local_application.get_or(for_account, AppId(0)) == AppId(10));
        assert(
            self.local_account
                .get_or(for_account, global::zero_address())
                == global::zero_address(),
        );
        true
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn maybe_local_data_example(&self, for_account: Address) -> bool {
        let (result, exists) = self.local_int.maybe(for_account);
        assert(exists);
        assert(result == 10);
        true
    }

    #[puya_sdk::method(resource_encoding = "index")]
    pub fn set_local_int(&self, for_account: Address, value: u64) {
        self.local_int.set(for_account, value);
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn set_local_data_example(
        &self,
        for_account: Address,
        value_asset: AssetId,
        value_account: Address,
        value_app: AppId,
        value_bytes: Bytes,
        value_bool: bool,
    ) -> bool {
        self.local_bytes.set(for_account, value_bytes);
        assert(self.local_bytes.value(for_account) == value_bytes);
        self.local_bool.set(for_account, value_bool);
        assert(self.local_bool.value(for_account) == value_bool);
        self.local_asset.set(for_account, value_asset);
        assert(self.local_asset.value(for_account) == value_asset);
        self.local_application.set(for_account, value_app);
        assert(self.local_application.value(for_account) == value_app);
        self.local_account.set(for_account, value_account);
        assert(self.local_account.value(for_account) == value_account);
        true
    }

    #[puya_sdk::method(resource_encoding = "index")]
    pub fn delete_local_data(&self, for_account: Address) {
        self.local_int.delete(for_account);
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn delete_local_data_example(&self, for_account: Address) -> bool {
        self.local_int.delete(for_account);
        self.local_bytes.delete(for_account);
        self.local_bool.delete(for_account);
        self.local_asset.delete(for_account);
        self.local_application.delete(for_account);
        self.local_account.delete(for_account);
        true
    }

    #[puya_sdk::method(
        resource_encoding = "index"
    )]
    pub fn pass_proxy_to_subroutine(&self, for_account: Address) -> u64 {
        read_local_int_plus_1(self.local_int.as_proxy(), for_account)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
