#![no_std]

//! Focused unified contract-trait fixture: `#[contract]` traits carry `#[state]` getters,
//! `#[method]` ABI methods, and plain helper defaults. The contract shell implements the trait
//! graph without any trait list; backend discovery collects the state getter from a diamond
//! (`UnifiedBaseState` via both `UnifiedBaseOps` and `UnifiedExtraOps`) and dispatches all
//! trait methods plus explicit contract methods. Both trait-impl overrides (`OpsExtraOps::tag`)
//! and inherent `#[method]` overrides (`ping`) take precedence over trait defaults.

use avm_sdk::{GlobalState, contract};

#[contract]
pub trait UnifiedBaseState {
    #[state(key = "version")]
    fn version(&self) -> GlobalState<u64>;

    fn next_version(&self) -> u64 {
        self.version().get() + 1
    }
}

#[contract]
pub trait UnifiedBaseOps: UnifiedBaseState {
    #[method]
    fn increment(&mut self) -> u64 {
        let next = self.next_version();
        self.version().set(next);
        next
    }

    #[method]
    fn ping(&self) -> u64 {
        11
    }
}

#[contract]
pub trait UnifiedExtraOps: UnifiedBaseState {
    #[method]
    fn tag(&self) -> u64 {
        2
    }
}

#[contract]
pub trait UnifiedOps: UnifiedBaseOps + UnifiedExtraOps {
    #[method]
    fn extra(&self) -> u64 {
        self.next_version()
    }
}

#[contract(name = "UnifiedContract")]
pub struct UnifiedContract;

impl UnifiedBaseState for UnifiedContract {}
impl UnifiedBaseOps for UnifiedContract {}
impl UnifiedExtraOps for UnifiedContract {
    fn tag(&self) -> u64 {
        20
    }
}
impl UnifiedOps for UnifiedContract {}

#[contract(name = "UnifiedContract")]
impl UnifiedContract {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.version().set(0);
    }

    // Explicit inherent ABI method overrides the `UnifiedBaseOps::ping` trait default.
    #[method]
    pub fn ping(&self) -> u64 {
        30
    }

    #[method]
    pub fn explicit(&mut self) -> u64 {
        self.increment() + self.tag()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
