//! Phase 3 ARC-4 / ARC-56 contract example: Counter + BoxMap user ledger.
#![no_std]

use avm_sdk::{Address, BoxMap, GlobalState, contract, global, packed, tx};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[packed]
#[derive(Copy, Clone)]
pub struct UserInfo {
    pub balance: u64,
    pub last_round: u64,
}

#[contract]
pub struct Counter {
    pub count: GlobalState<u64>,
    pub owner: GlobalState<Address>,
    pub users: BoxMap<Address, UserInfo>,
}

#[contract]
impl Counter {
    #[bare(create)]
    pub fn create(&self) {
        self.count.set(0);
        self.owner.set(tx::sender());
    }

    #[method]
    pub fn increment(&self, amount: u64) -> u64 {
        let next = self.count.get() + amount;
        self.count.set(next);
        next
    }

    #[method(readonly)]
    pub fn get_count(&self) -> u64 {
        self.count.get()
    }

    #[method(abi = "set_user(address,uint64)(uint64,uint64)")]
    pub fn set_user(&self, user: Address, balance: u64) -> UserInfo {
        avm_sdk::assert(tx::sender() == self.owner.get());
        let info = UserInfo {
            balance,
            last_round: global::round(),
        };
        self.users.set(user, info);
        info
    }
}
