#![no_std]

use avm_sdk::{Address, contract, method, template_var};

#[contract]
pub struct ReferenceAccount;

#[contract]
impl ReferenceAccount {
    #[method]
    pub fn get_account_balance(&self) -> u64 {
        let account: Address = template_var("KNOWN_ACCOUNT");
        account.balance()
    }

    #[method]
    pub fn get_account_balance_with_arg(&self, account: Address) -> u64 {
        account.balance()
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
