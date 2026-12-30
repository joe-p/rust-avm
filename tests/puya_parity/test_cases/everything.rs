#![no_std]

use puya_sdk::{Address, GlobalState, LocalState, OnCompletion, String, arc4, assert, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

mod constants {
    use puya_sdk::Address;
    pub const EXT_ONE: u64 = 1;
    #[inline(always)]
    pub fn banned() -> Address {
        puya_macros::address!("VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA")
    }
}

mod my_base {
    use puya_sdk::{Address, GlobalState, arc4, tx};

    pub trait MyBase {
        fn creator_state(&self) -> GlobalState<Address>;

        fn remember_creator(&self) {
            self.creator_state().set(tx::sender());
        }
    }

    pub trait MyMiddleBase: MyBase {
        fn base_calculate(&self, a: arc4::UInt64, b: arc4::UInt64) -> arc4::UInt64 {
            arc4::UInt64::from_u64(a.as_u64() + b.as_u64())
        }
    }

    pub fn multiplicative_identity() -> u64 {
        1
    }
}

use my_base::{MyBase, MyMiddleBase, multiplicative_identity};

const ZERO: u64 = 0;
const _ONE: u64 = ZERO + (ZERO * 2) + (2 - 1) / constants::EXT_ONE;

fn positive_one() -> u64 {
    1
}

#[puya_macros::contract(name = "MyContract")]
pub struct Everything {
    pub creator: GlobalState<Address>,
    pub counter: GlobalState<u64>,
    pub name: LocalState<arc4::String>,
}

impl MyBase for Everything {
    fn creator_state(&self) -> GlobalState<Address> {
        GlobalState::new(b"creator")
    }
}

impl MyMiddleBase for Everything {}

#[puya_macros::contract(name = "MyContract")]
impl Everything {
    #[puya_macros::method(create = "require")]
    pub fn create(&self) {
        self.check_ban_list();
        self.remember_creator();
        self.counter.set(ZERO);
    }

    #[puya_macros::method(allow_actions = ["NoOp", "OptIn"])]
    pub fn register(&self, name: arc4::String) {
        self.check_ban_list();
        if tx::on_completion() == OnCompletion::OptIn as u64 {
            let (_sender_name, existed) = self.name.maybe(0u64);
            if !existed {
                self.counter.set(self.counter.value() + multiplicative_identity());
            }
        }
        self.name.set(0u64, name);
    }

    #[puya_macros::method]
    pub fn say_hello(&self) -> arc4::String {
        self.check_ban_list();
        let (name, exists) = self.name.maybe(0u64);
        if !exists {
            return arc4::String::from_str("Howdy stranger!");
        }
        arc4::String::from_native(
            String::from_str("Hello, ")
                .concat(name.native())
                .concat(String::from_str("!")),
        )
    }

    #[puya_macros::method]
    pub fn calculate(&self, a: arc4::UInt64, b: arc4::UInt64) -> arc4::UInt64 {
        let c = self.base_calculate(a, b);
        arc4::UInt64::from_u64(c.as_u64() * b.as_u64())
    }

    #[puya_macros::method(allow_actions = ["CloseOut"])]
    pub fn close_out(&self) {
        self.remove_sender();
    }

    #[puya_macros::bare(clear)]
    pub fn clear_state(&self) -> bool {
        self.remove_sender();
        true
    }

    fn check_ban_list(&self) {
        assert(tx::sender() != constants::banned());
    }

    fn remove_sender(&self) {
        self.counter.set(self.counter.value() - positive_one());
    }
}
