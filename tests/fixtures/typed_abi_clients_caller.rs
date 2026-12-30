//! Cross-crate contract fixture using `typed_abi_common::__avm_client_ExternalVault` and
//! implementing the external interface for ARC-56/router composition.
#![no_std]

use avm_sdk::arc4::{AbiPayment, InnerTxnFee};
use avm_sdk::{Address, AppId, Bytes, contract, interface_stub_impl};
use typed_abi_common::{ExternalVault, Quote, TransferAmount};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[contract]
pub struct ExternalCaller;

#[contract(interfaces = [ExternalVault])]
impl ExternalCaller {
    #[method]
    pub fn forward_deposit(
        &self,
        target: AppId,
        receiver: Address,
        amount: TransferAmount,
    ) -> Quote {
        typed_abi_common::__avm_client_ExternalVault::deposit(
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
        typed_abi_common::__avm_client_ExternalVault::echo(target, data).submit_ret()
    }

    #[method]
    pub fn forward_ping(&self, target: AppId) {
        typed_abi_common::__avm_client_ExternalVault::ping(target).submit();
    }

    #[method]
    pub fn local_method(&self, x: u64) -> u64 {
        x + 1
    }

    #[method]
    pub fn selector_check(&self) {
        avm_sdk::assert(
            avm_sdk::arc4::method_selector(ExternalCaller::forward_echo)
                == avm_sdk::Bytes::from_slice(&[0x5a, 0x52, 0xce, 0x36]),
        );
    }
}

interface_stub_impl!(ExternalVault for ExternalCaller);
