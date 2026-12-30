#![no_std]

//! Focused fixture for the ARC-4 encode/decode bridge: state read + log and ABI
//! argument echo must trigger Puya's `EncodeDecodePairElimination` so the decoded
//! tuple is not re-encoded, while strict ABI validation (length checks) remains.

use puya_sdk::{GlobalState, arc4_struct, contract, method};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Pair {
    pub a: u64,
    pub b: u64,
}

#[contract]
pub struct BridgeTest {
    pub pair: GlobalState<Pair>,
}

#[contract]
impl BridgeTest {
    #[method]
    pub fn log_pair(&self) {
        puya_sdk::log(self.pair.value().to_bytes());
    }

    #[method]
    pub fn echo_pair(&self, p: Pair) -> Pair {
        p
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
