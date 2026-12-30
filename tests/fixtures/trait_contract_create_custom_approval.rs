#![no_std]

//! Trait create-mode + custom approval fixture: contract traits declare `create = "require"`
//! and `create = "allow"` ABI methods, the shell overrides `approval_program()` to route
//! through `__avm_abi_router`, and `#[init]` still runs on creation (setting `version` to a
//! distinct marker value).

use avm_sdk::{Bytes, GlobalState, contract};

#[contract]
pub trait RequireCreateOps {
    #[state(key = "version")]
    fn version(&self) -> GlobalState<u64>;

    #[method(create = "require")]
    fn create_via_require(&self, version: u64) {
        self.version().set(version);
    }

    #[method]
    fn ping(&self) -> u64 {
        1
    }
}

#[contract]
pub trait AllowCreateOps: RequireCreateOps {
    #[method(create = "allow")]
    fn create_via_allow(&self) {
        self.version().set(9);
    }
}

#[contract(name = "CreateCustomApproval")]
pub struct CreateCustomApproval;

impl RequireCreateOps for CreateCustomApproval {}
impl AllowCreateOps for CreateCustomApproval {}

#[contract(name = "CreateCustomApproval")]
impl CreateCustomApproval {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.version().set(4242);
    }

    pub fn approval_program(&mut self) -> bool {
        avm_sdk::log(Bytes::from_str("custom-approval"));
        self.__avm_abi_router()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
