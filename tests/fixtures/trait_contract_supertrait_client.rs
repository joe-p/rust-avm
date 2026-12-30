#![no_std]

//! Method-bearing supertrait typed-client fixture: `BaseOps: ClientState` and
//! `DerivedOps: BaseOps` must each emit a `__avm_client_<Trait>` module whose stateless marker
//! satisfies the supertrait chain. The contract calls both generated clients so their selectors
//! are present in the emitted approval TEAL.

use avm_sdk::{AppId, GlobalState, contract};

#[contract]
pub trait ClientState {
    #[state(key = "x")]
    fn x(&self) -> GlobalState<u64>;
}

#[contract]
pub trait BaseOps: ClientState {
    #[method]
    fn base_ping(&self, value: u64) -> u64;
}

#[contract]
pub trait DerivedOps: BaseOps {
    #[method]
    fn derived_ping(&self, value: u64) -> u64;
}

#[contract]
pub struct SupertraitClient;

impl ClientState for SupertraitClient {}
impl BaseOps for SupertraitClient {}
impl DerivedOps for SupertraitClient {}

#[contract]
impl SupertraitClient {
    #[method]
    pub fn call_base(&self, target: AppId, value: u64) -> u64 {
        crate::__avm_client_BaseOps::base_ping(target, value).submit_ret()
    }

    #[method]
    pub fn call_derived(&self, target: AppId, value: u64) -> u64 {
        crate::__avm_client_DerivedOps::derived_ping(target, value).submit_ret()
    }

    #[method]
    pub fn selector_check(&self) {
        avm_sdk::assert(
            avm_sdk::arc4::method_selector(<SupertraitClient as BaseOps>::base_ping)
                == avm_sdk::Bytes::from_slice(&[0x61, 0x92, 0x20, 0xc5]),
        );
        avm_sdk::assert(
            avm_sdk::arc4::method_selector(<SupertraitClient as DerivedOps>::derived_ping)
                == avm_sdk::Bytes::from_slice(&[0x64, 0x27, 0x34, 0x4a]),
        );
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
