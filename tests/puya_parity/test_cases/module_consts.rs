#![no_std]

use puya_sdk::{Address, address_bytes, approval, assert, clear, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

mod constants4 {
    pub const FOUR: u64 = 4;
}

mod constants3 {
    pub use super::constants4::FOUR;
    pub const THREE: u64 = FOUR - 1;
}

mod constants2 {
    use puya_sdk::address_bytes;
    pub const HACKER_BYTES: &[u8; 32] =
        address_bytes!("VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA");
}

mod constants {
    pub use super::constants2::HACKER_BYTES;
    pub use super::constants3::THREE;
    pub const ONE: u64 = 1;
    pub const TWO: u64 = ONE + ONE;
    pub const CHECK: bool = ONE + TWO == THREE;
}

#[approval]
pub fn approval() -> bool {
    assert(constants::CHECK);
    assert(tx::num_app_args() == 0);
    let hacker = Address::from_const_bytes(constants::HACKER_BYTES);
    assert(tx::sender() != hacker);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
