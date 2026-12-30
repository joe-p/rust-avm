#![no_std]

use puya_sdk::{Array, GlobalState, LocalState, StateBox, arc4_struct, contract, method, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TupleWithMutable {
    pub arr: Array<u64>,
    pub bar: u64,
}

#[contract]
pub struct NestedTuplesStorage {
    #[state(key = "box")]
    pub box_val: StateBox<TupleWithMutable>,
    pub glob: GlobalState<TupleWithMutable>,
    pub loc: LocalState<TupleWithMutable>,
    pub tup: GlobalState<TupleWithMutable>,
}

#[contract]
impl NestedTuplesStorage {
    #[method(on_completion = "OptIn")]
    pub fn bootstrap(&mut self) {
        let mut t = self.tup.get();
        t.arr = Array::from((0u64,));
        self.box_val.set(t);
        self.loc.set(tx::sender(), t);
    }

    #[method]
    pub fn mutate_tuple(&mut self, val: u64) {
        let mut t = self.tup.get();
        t.arr.push(val);
        self.tup.set(t);
    }

    #[method]
    pub fn mutate_box(&mut self, val: u64) {
        let mut t = self.box_val.get();
        t.arr.push(val);
        self.box_val.set(t);
    }

    #[method]
    pub fn mutate_global(&mut self, val: u64) {
        let mut t = self.glob.get();
        t.arr.push(val);
        self.glob.set(t);
    }

    #[method]
    pub fn mutate_local(&mut self, val: u64) {
        let mut t = self.loc.get(tx::sender());
        t.arr.push(val);
        self.loc.set(tx::sender(), t);
    }
}
