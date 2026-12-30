//! Dynamic group whose first transaction is conditional (`push_if` on an empty builder),
//! followed by a terminal typed ARC-4 call. Verifies the runtime `begin_or_next` path emits
//! no closures/runtime arrays.
#![no_std]

use avm_sdk::arc4::{AbiGroup, AbiPayment};
use avm_sdk::arc4_struct;
use avm_sdk::{Address, AppId, contract, interface, interface_stub_impl};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub total: u64,
    pub who: Address,
}

#[interface]
pub trait Target {
    #[method]
    fn record(&self, value: u64) -> Receipt;
}

#[contract]
pub struct DynamicFirst;

#[contract(interfaces = [Target])]
impl DynamicFirst {
    #[method]
    pub fn record(&self, value: u64) -> Receipt {
        Receipt {
            total: value,
            who: Address::zero(),
        }
    }

    #[method]
    pub fn maybe_first(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        flag: bool,
        value: u64,
    ) -> u64 {
        let group = AbiGroup::new().push_if(flag, AbiPayment::new(receiver, amount));
        group
            .call(crate::__avm_client_Target::record(target, value))
            .submit_ret()
            .total
    }

    #[method]
    pub fn counted_group(
        &self,
        target: AppId,
        receiver: Address,
        amount: u64,
        value: u64,
    ) -> u64 {
        let group = AbiGroup::new_counted().push(AbiPayment::new(receiver, amount));
        let (ret, receipt) = crate::__avm_client_Target::record(target, value)
            .with_group(group)
            .submit_ret_receipt();
        ret.total + receipt.app_call_group_index + receipt.group_size
    }
}

interface_stub_impl!(Target for DynamicFirst);
