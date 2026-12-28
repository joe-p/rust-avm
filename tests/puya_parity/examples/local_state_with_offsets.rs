#![no_std]

use avm_sdk::{Bytes, LocalState, OnCompletion, tx};

#[avm_sdk::contract(name = "LocalStateWithOffsets")]
pub struct LocalStateContract {
    local: LocalState<Bytes>,
}

#[avm_sdk::contract(name = "LocalStateWithOffsets")]
impl LocalStateContract {
    fn get_guaranteed_data(&self, for_account: u64) -> Bytes {
        self.local.value(for_account)
    }

    fn get_data_with_default(&self, for_account: u64, default: Bytes) -> Bytes {
        self.local.get_or(for_account, default)
    }

    fn get_data_or_assert(&self, for_account: u64) -> Bytes {
        let (result, exists) = self.local.maybe(for_account);
        avm_sdk::assert(exists);
        result
    }

    fn set_data(&self, for_account: u64, value: Bytes) {
        self.local.set(for_account, value);
    }

    fn delete_data(&self, for_account: u64) {
        self.local.delete(for_account);
    }

    #[avm_sdk::approval]
    pub fn approval_program(&mut self) -> bool {
        if tx::application_id() == 0 {
            return true;
        }
        let oc = tx::on_completion();
        if oc != OnCompletion::NoOp as u64 && oc != OnCompletion::OptIn as u64 {
            return false;
        }
        let num_args = tx::num_app_args();
        if num_args < 1 {
            return false;
        }
        let offset = tx::app_arg(0).as_u64();
        let method = tx::app_arg(1);
        if num_args == 2 {
            if method == Bytes::from_slice(b"get_guaranteed_data") {
                avm_sdk::log(self.get_guaranteed_data(offset));
            } else if method == Bytes::from_slice(b"get_data_or_assert") {
                avm_sdk::log(self.get_data_or_assert(offset));
            } else if method == Bytes::from_slice(b"delete_data") {
                self.delete_data(offset);
                avm_sdk::log(Bytes::from_slice(b"Deleted"));
            } else {
                return false;
            }
            true
        } else if num_args == 3 {
            if method == Bytes::from_slice(b"set_data") {
                self.set_data(offset, tx::app_arg(2));
            } else if method == Bytes::from_slice(b"get_data_with_default") {
                avm_sdk::log(self.get_data_with_default(offset, tx::app_arg(2)));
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
    avm_sdk::abort()
}
