#![no_std]

use avm_sdk::{Address, Bytes, GlobalState, contract, interface, interface_stub_impl};

#[interface]
pub trait CounterInterface {
    #[method(create = "require")]
    fn create(&self);

    #[method]
    fn bump(&self, amount: u64);

    #[method(readonly)]
    fn get(&self) -> u64;

    #[method(allow_actions = ["UpdateApplication"])]
    fn update_it(&self);

    #[method]
    fn echo_addr(&self, who: Address, data: Bytes) -> Bytes;
}

#[interface]
pub trait ExtraInterface {
    #[method(name = "named_ping")]
    fn ping(&self, value: u64) -> u64;

    #[method]
    fn tail(&self);
}

#[contract(state_totals(global_uints = 1))]
pub struct ViaStub {
    #[state(key = "counter")]
    counter: GlobalState<u64>,
}

#[contract(interfaces = [CounterInterface, ExtraInterface])]
impl ViaStub {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.counter.set(0);
    }

    #[method]
    pub fn extra(&self) -> u64 {
        7
    }
}

interface_stub_impl!(CounterInterface for ViaStub);

impl ExtraInterface for ViaStub {
    fn ping(&self, value: u64) -> u64 {
        value + 1
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
