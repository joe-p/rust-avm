#![no_std]

use puya_sdk::gtxn::PaymentTxn;
use puya_sdk::{Address, BoxMap, assert, contract, global, method, tx};

const BOX_MBR_BASE: u64 = 2_500;
const BOX_MBR_PER_BYTE: u64 = 400;
const COUNTER_BOX_KEY_LENGTH: u64 = 7 + 32;
const COUNTER_BOX_VALUE_LENGTH: u64 = 8;
const COUNTER_BOX_MBR: u64 =
    BOX_MBR_BASE + (COUNTER_BOX_KEY_LENGTH + COUNTER_BOX_VALUE_LENGTH) * BOX_MBR_PER_BYTE;

#[contract]
pub struct ReferenceBox {
    #[state(key_prefix = "counter")]
    account_box_counter: BoxMap<Address, u64>,
}

#[contract]
impl ReferenceBox {
    #[method]
    pub fn increment_box_counter(&mut self, pay_mbr: PaymentTxn) -> u64 {
        let (mut counter, exists) = self.account_box_counter.maybe(tx::sender());
        if !exists {
            assert(pay_mbr.amount() >= COUNTER_BOX_MBR);
            assert(pay_mbr.receiver() == global::current_application_address());
            counter = 0;
        }
        let new_count = counter + 1;
        self.account_box_counter.set(tx::sender(), new_count);
        new_count
    }

    #[method(readonly)]
    pub fn get_box_counter(&self) -> u64 {
        self.account_box_counter.get_or(tx::sender(), 0)
    }

    #[method(readonly)]
    pub fn get_box_counter_for_account(&self, account: Address) -> u64 {
        self.account_box_counter.get_or(account, 0)
    }

    #[method(readonly)]
    pub fn get_box_mbr(&self) -> u64 {
        COUNTER_BOX_MBR
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
