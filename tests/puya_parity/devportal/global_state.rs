#![no_std]

use avm_sdk::{Address, AppId, AssetId, Bytes, GlobalState, String};

#[avm_sdk::contract]
pub struct GlobalStorage {
    global_int_full: GlobalState<u64>,
    global_int_simplified: GlobalState<u64>,
    global_int_no_default: GlobalState<u64>,
    global_bytes_full: GlobalState<Bytes>,
    global_bytes_simplified: GlobalState<Bytes>,
    global_bytes_no_default: GlobalState<Bytes>,
    global_bool_simplified: GlobalState<bool>,
    global_bool_no_default: GlobalState<bool>,
    global_asset: GlobalState<AssetId>,
    global_application: GlobalState<AppId>,
    global_account: GlobalState<Address>,
}

fn get_global_state_plus_1(state: GlobalState<u64>) -> u64 {
    state.value() + 1
}

fn read_global_uint64(key: Bytes) -> u64 {
    GlobalState::<u64>::from_bytes_key(key).value()
}

fn read_global_bytes(key: String) -> Bytes {
    GlobalState::<Bytes>::from_bytes_key(key.as_bytes()).value()
}

#[avm_sdk::contract]
impl GlobalStorage {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.global_int_full.set(50);
        self.global_int_simplified.set(10);
        self.global_bytes_full.set(Bytes::from_slice(b"Hello"));
        self.global_bytes_simplified
            .set(Bytes::from_slice(b"Hello"));
        self.global_bool_simplified.set(true);
    }

    #[avm_sdk::method]
    pub fn get_global_state(&self) -> u64 {
        self.global_int_no_default.get_or(0)
    }

    #[avm_sdk::method]
    pub fn maybe_global_state(&self) -> (u64, bool) {
        let (mut value, exists) = self.global_int_no_default.maybe();
        if !exists {
            value = 0;
        }
        (value, exists)
    }

    #[avm_sdk::method]
    pub fn get_global_state_example(&self) -> bool {
        avm_sdk::assert(self.global_int_full.get_or(0) == 50);
        avm_sdk::assert(self.global_int_simplified.value() == 10);
        avm_sdk::assert(self.global_int_no_default.get_or(0) == 0);
        avm_sdk::assert(
            self.global_bytes_full.get_or(Bytes::from_slice(b"default"))
                == Bytes::from_slice(b"Hello"),
        );
        true
    }

    #[avm_sdk::method]
    pub fn maybe_global_state_example(&self) -> bool {
        let (int_value, int_exists) = self.global_int_full.maybe();
        avm_sdk::assert(int_exists);
        avm_sdk::assert(int_value == 50);

        let (bytes_value, bytes_exists) = self.global_bytes_full.maybe();
        avm_sdk::assert(bytes_exists);
        avm_sdk::assert(bytes_value == Bytes::from_slice(b"Hello"));

        let (_asset, asset_exists) = self.global_asset.maybe();
        avm_sdk::assert(!asset_exists);
        true
    }

    #[avm_sdk::method]
    pub fn check_global_state_example(&self) -> bool {
        avm_sdk::assert(self.global_int_full.value() == 50);
        avm_sdk::assert(self.global_bytes_full.value() == Bytes::from_slice(b"Hello"));
        avm_sdk::assert(self.global_int_simplified.value() == 10);
        avm_sdk::assert(self.global_bytes_simplified.value() == Bytes::from_slice(b"Hello"));
        avm_sdk::assert(self.global_bool_simplified.value());
        avm_sdk::assert(!self.global_int_no_default.exists());
        avm_sdk::assert(!self.global_bytes_no_default.exists());
        avm_sdk::assert(!self.global_bool_no_default.exists());
        true
    }

    #[avm_sdk::method]
    pub fn set_global_state(&self, value: Bytes) {
        self.global_bytes_full.set(value);
    }

    #[avm_sdk::method(
        abi = "set_global_state_example(byte[],asset,application,account,bool)void",
        resource_encoding = "index"
    )]
    pub fn set_global_state_example(
        &self,
        value_bytes: Bytes,
        value_asset: AssetId,
        value_app: AppId,
        value_account: Address,
        value_bool: bool,
    ) {
        self.global_bytes_no_default.set(value_bytes);
        avm_sdk::assert(self.global_bytes_no_default.value() == value_bytes);

        self.global_bool_no_default.set(value_bool);
        avm_sdk::assert(self.global_bool_no_default.value() == value_bool);

        self.global_asset.set(value_asset);
        self.global_application.set(value_app);
        self.global_account.set(value_account);

        self.global_int_simplified.set(99);
        avm_sdk::assert(self.global_int_simplified.value() == 99);
    }

    #[avm_sdk::method]
    pub fn del_global_state(&self) -> bool {
        self.global_int_full.delete();
        let (_v, exists) = self.global_int_full.maybe();
        avm_sdk::assert(!exists);
        true
    }

    #[avm_sdk::method]
    pub fn del_global_state_example(&self) -> bool {
        self.global_bytes_no_default.delete();
        self.global_bool_no_default.delete();
        self.global_asset.delete();
        true
    }

    #[avm_sdk::method]
    pub fn pass_proxy_to_subroutine(&self) -> u64 {
        self.global_int_no_default.set(44);
        get_global_state_plus_1(self.global_int_no_default.as_proxy())
    }

    #[avm_sdk::method]
    pub fn dynamic_key_access(&self) -> (u64, Bytes) {
        self.global_int_no_default.set(7);
        self.global_bytes_no_default.set(Bytes::from_slice(b"hi"));
        (
            read_global_uint64(Bytes::from_slice(b"global_int_no_default")),
            read_global_bytes(String::from_str("global_bytes_no_default")),
        )
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
