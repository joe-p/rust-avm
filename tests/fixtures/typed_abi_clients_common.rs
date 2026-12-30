//! Cross-crate common library fixture for generated typed client tests: declares shared
//! `#[arc4_struct]`/type-alias types and an `#[puya_sdk::contract]` trait (state getter + ABI
//! methods) whose companion `__puya_client_ExternalVault` module must be usable from a separate
//! contract crate, and whose local trait impl is automatically discovered there.
#![no_std]

use puya_sdk::{Address, Bytes, GlobalState, arc4_struct, contract};

pub type TransferAmount = u64;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Quote {
    pub amount: TransferAmount,
    pub receiver: Address,
}

#[contract]
pub trait ExternalVault {
    fn ext_counter(&self) -> GlobalState<u64>;

    #[method]
    fn bump_ext(&mut self) {
        let next = self.ext_counter().get() + 1;
        self.ext_counter().set(next);
    }

    #[method]
    fn deposit(
        &self,
        pay: puya_sdk::gtxn::PaymentTxn,
        amount: TransferAmount,
        receiver: Address,
    ) -> Quote;

    #[method(name = "ext_echo")]
    fn echo(&self, data: Bytes) -> Bytes;

    #[method]
    fn ping(&self);
}
