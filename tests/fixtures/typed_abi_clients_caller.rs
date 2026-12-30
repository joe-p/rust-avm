//! Cross-crate contract fixture using `typed_abi_common::__puya_client_ExternalVault` and
//! implementing the external contract trait for automatic ARC-56/router discovery.
#![no_std]

use puya_sdk::arc4::{AbiPayment, InnerTxnFee};
use puya_sdk::{Address, AppId, Bytes, contract};
use typed_abi_common::{ExternalVault, Quote, TransferAmount};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[contract]
pub struct ExternalCaller;

#[contract]
impl ExternalCaller {
    #[method]
    pub fn forward_deposit(
        &self,
        target: AppId,
        receiver: Address,
        amount: TransferAmount,
    ) -> Quote {
        typed_abi_common::__puya_client_ExternalVault::deposit(
            target,
            AbiPayment::new(receiver, amount),
            amount,
            receiver,
        )
        .fee(InnerTxnFee::Pooled)
        .submit_ret()
    }

    #[method]
    pub fn forward_echo(&self, target: AppId, data: Bytes) -> Bytes {
        typed_abi_common::__puya_client_ExternalVault::echo(target, data).submit_ret()
    }

    #[method]
    pub fn forward_ping(&self, target: AppId) {
        typed_abi_common::__puya_client_ExternalVault::ping(target).submit();
    }

    #[method]
    pub fn local_method(&self, x: u64) -> u64 {
        x + 1
    }

    #[method]
    pub fn selector_check(&self) {
        puya_sdk::assert(
            puya_sdk::arc4::method_selector(ExternalCaller::forward_echo)
                == puya_sdk::Bytes::from_slice(&[0x5a, 0x52, 0xce, 0x36]),
        );
    }
}

impl ExternalVault for ExternalCaller {}
