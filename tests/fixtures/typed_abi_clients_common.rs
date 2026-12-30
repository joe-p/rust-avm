//! Cross-crate common library fixture for generated typed client tests: declares shared
//! `#[arc4_struct]`/type-alias types and an `#[avm_sdk::interface]` trait whose companion
//! `__avm_client_ExternalVault` module must be usable from a separate contract crate.
#![no_std]

use avm_sdk::{Address, Bytes, arc4_struct, interface};

pub type TransferAmount = u64;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Quote {
    pub amount: TransferAmount,
    pub receiver: Address,
}

#[interface]
pub trait ExternalVault {
    #[method]
    fn deposit(
        &self,
        pay: avm_sdk::gtxn::PaymentTxn,
        amount: TransferAmount,
        receiver: Address,
    ) -> Quote;

    #[method(name = "ext_echo")]
    fn echo(&self, data: Bytes) -> Bytes;

    #[method]
    fn ping(&self);
}
