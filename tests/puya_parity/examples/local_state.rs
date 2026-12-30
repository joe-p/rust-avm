#![no_std]

use puya_sdk::{Address, Bytes, LocalState, OnCompletion, String, assert, tx};

#[puya_sdk::contract]
pub struct LocalStateContract {
    local: LocalState<Bytes>,
    local_bool: LocalState<bool>,
}

fn get_local_state_length(state: LocalState<Bytes>, account: Address) -> u64 {
    state.value(account).len()
}

fn local_bytes_exists(account: Address, key: Bytes) -> bool {
    LocalState::<Bytes>::from_bytes_key(key).exists(account)
}

fn read_local_bytes(account: Address, key: String) -> Bytes {
    LocalState::<Bytes>::from_bytes_key(key.as_bytes()).value(account)
}

#[puya_sdk::contract]
impl LocalStateContract {
    fn get_guaranteed_data(&self, for_account: Address) -> Bytes {
        let result = self.local.value(for_account);
        assert(result.len() == get_local_state_length(self.local.as_proxy(), for_account));
        assert(local_bytes_exists(for_account, Bytes::from_slice(b"local")));
        assert(read_local_bytes(for_account, String::from_str("local")) == result);
        result
    }

    fn get_data_with_default(&self, for_account: Address, default: Bytes) -> Bytes {
        self.local.get_or(for_account, default)
    }

    fn get_data_or_assert(&self, for_account: Address) -> Bytes {
        let (result, exists) = self.local.maybe(for_account);
        assert(exists);
        result
    }

    fn set_data(&self, for_account: Address, value: Bytes) {
        self.local.set(for_account, value);
    }

    fn delete_data(&self, for_account: Address) {
        self.local.delete(for_account);
    }

    #[puya_sdk::approval]
    pub fn approval_program(&mut self) -> bool {
        if tx::application_id() == 0 {
            return true;
        }
        let oc = tx::on_completion();
        if oc != OnCompletion::NoOp as u64 && oc != OnCompletion::OptIn as u64 {
            return false;
        }
        let num_args = tx::num_app_args();
        if num_args == 0 {
            return false;
        }
        let method = tx::app_arg(0);
        if num_args == 1 {
            if method == Bytes::from_slice(b"get_guaranteed_data") {
                puya_sdk::log(self.get_guaranteed_data(tx::sender()));
            } else if method == Bytes::from_slice(b"get_data_or_assert") {
                puya_sdk::log(self.get_data_or_assert(tx::sender()));
            } else if method == Bytes::from_slice(b"delete_data") {
                self.delete_data(tx::sender());
                puya_sdk::log(Bytes::from_slice(b"Deleted"));
            } else {
                return false;
            }
            true
        } else if num_args == 2 {
            if method == Bytes::from_slice(b"set_data") {
                self.set_data(tx::sender(), tx::app_arg(1));
            } else if method == Bytes::from_slice(b"get_data_with_default") {
                puya_sdk::log(self.get_data_with_default(tx::sender(), tx::app_arg(1)));
            } else {
                return false;
            }
            true
        } else {
            false
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
