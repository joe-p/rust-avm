#![no_std]

use avm_sdk::{approval, clear};

mod shared_structs {
    use avm_sdk::arc4::Bool;
    use avm_sdk::arc4_struct;

    #[arc4_struct]
    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct Flags {
        pub a: Bool,
        pub b: Bool,
        pub c: Bool,
        pub d: Bool,
    }
}

#[approval]
pub fn approval() -> u64 {
    let flags = shared_structs::Flags {
        a: avm_sdk::arc4::Bool::new(true),
        b: avm_sdk::arc4::Bool::new(false),
        c: avm_sdk::arc4::Bool::new(true),
        d: avm_sdk::arc4::Bool::new(false),
    };
    avm_sdk::log(flags.to_bytes());
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
