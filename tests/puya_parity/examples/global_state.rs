#![no_std]

use puya_sdk::{Address, AppId, AssetId, Bytes, GlobalState, String, assert};

#[puya_sdk::contract]
pub struct AppStateContract {
    global_int_full: GlobalState<u64>,
    global_int_simplified: GlobalState<u64>,
    global_int_no_default: GlobalState<u64>,
    global_bytes_full: GlobalState<Bytes>,
    global_bytes_simplified: GlobalState<Bytes>,
    global_bytes_no_default: GlobalState<Bytes>,
    global_bool_full: GlobalState<bool>,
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

#[puya_sdk::contract]
impl AppStateContract {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.global_int_full.set(55);
        self.global_int_simplified.set(33);
        self.global_bytes_full.set(Bytes::from_slice(b"Hello"));
        self.global_bytes_simplified
            .set(Bytes::from_slice(b"Hello"));
        self.global_bool_full.set(false);
        self.global_bool_simplified.set(true);
    }

    #[puya_sdk::approval]
    pub fn approval_program(&mut self) -> bool {
        assert(self.global_int_simplified.value() == 33);
        assert(self.global_int_full.exists());
        assert(self.global_int_full.value() == 55);
        assert(!self.global_int_no_default.exists());
        self.global_int_no_default.set(44);
        let (i_value, i_exists) = self.global_int_no_default.maybe();
        assert(i_exists);
        assert(i_value == 44);
        assert(read_global_uint64(Bytes::from_slice(b"global_int_no_default")) == 44);

        assert(self.global_bytes_simplified.value() == Bytes::from_slice(b"Hello"));
        assert(self.global_bytes_full.exists());
        assert(self.global_bytes_full.value() == Bytes::from_slice(b"Hello"));
        assert(
            self.global_bytes_full
                .get_or(Bytes::from_slice(b"default"))
                == Bytes::from_slice(b"Hello"),
        );
        assert(!self.global_bytes_no_default.exists());
        self.global_bytes_no_default
            .set(Bytes::from_slice(b"World"));
        let (b_value, b_exists) = self.global_bytes_no_default.maybe();
        assert(b_exists);
        assert(b_value == Bytes::from_slice(b"World"));
        assert(
            read_global_bytes(String::from_str("global_bytes_no_default"))
                == Bytes::from_slice(b"World"),
        );
        self.global_bytes_no_default.delete();
        let (_b_value, b_exists) = self.global_bytes_no_default.maybe();
        assert(!b_exists);

        assert(
            self.global_bytes_no_default
                .get_or(Bytes::from_slice(b"default"))
                == Bytes::from_slice(b"default"),
        );

        assert(self.global_bool_full.exists());
        assert(!self.global_bool_no_default.exists());
        self.global_bool_no_default.set(true);

        assert(!self.global_bool_full.value());
        assert(self.global_bool_simplified.value());
        assert(self.global_bool_no_default.value());

        assert(get_global_state_plus_1(self.global_int_no_default.as_proxy()) == 45);
        true
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
