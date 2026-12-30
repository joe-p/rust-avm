#![no_std]

use puya_sdk::{GlobalState, contract, init, logged_assert, logged_err, method};

#[contract]
pub struct LoggedErrors {
    balance: GlobalState<u64>,
}

#[contract]
impl LoggedErrors {
    #[init]
    pub fn init(&mut self) {
        self.balance.set(0);
    }

    #[method]
    pub fn deposit(&mut self, amount: u64) -> u64 {
        let next = self.balance.value() + amount;
        self.balance.set(next);
        next
    }

    #[method]
    pub fn withdraw(&mut self, amount: u64) -> u64 {
        logged_assert!(
            amount > 0,
            "amountError01",
            "amount must be positive",
            desc = "Withdrawal amount must be greater than zero"
        );
        let bal = self.balance.value();
        logged_assert!(amount <= bal, "amountError02", "insufficient balance");
        let next = bal - amount;
        self.balance.set(next);
        next
    }

    #[method]
    pub fn reject(&self, code: u64) -> u64 {
        if code == 0 {
            logged_err!("codeRange00", "code zero is reserved");
        }
        if code > 100 {
            logged_err!("codeRange01", "code out of range");
        }
        code
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
