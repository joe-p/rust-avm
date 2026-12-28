#![no_std]

use avm_sdk::{Address, Array, BoxMap, GlobalState, LocalState, StateBox, arc4, tx};

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyStruct {
    pub bar: arc4::UInt64,
    pub baz: arc4::String,
}

pub type MyArray = Array<MyStruct>;

fn get_struct() -> MyStruct {
    MyStruct {
        bar: arc4::UInt64::from_u64(1),
        baz: arc4::String::from_str("baz"),
    }
}

#[avm_sdk::contract]
pub struct Contract {
    glob: GlobalState<MyArray>,
    loc: LocalState<MyArray>,
    #[state(key = "box")]
    box_: StateBox<MyArray>,
    map: BoxMap<Address, MyArray>,
}

#[avm_sdk::contract]
impl Contract {
    #[avm_sdk::bare(allow_actions = ["OptIn"])]
    pub fn opt_in(&self) {
        let sender = tx::sender();
        self.glob.set(MyArray::new());
        self.box_.set(MyArray::new());
        self.loc.set(sender, MyArray::new());
        self.map.set(sender, MyArray::new());
    }

    #[avm_sdk::method]
    pub fn append(&self) {
        let sender = tx::sender();
        let s = get_struct();

        let mut g = self.glob.value();
        g.push(s);
        self.glob.set(g);

        let mut l = self.loc.value(sender);
        l.push(s);
        self.loc.set(sender, l);

        let mut b = self.box_.get();
        b.push(s);
        self.box_.set(b);

        let mut m = self.map.get(sender);
        m.push(s);
        self.map.set(sender, m);
    }

    #[avm_sdk::method]
    pub fn modify(&self) {
        let sender = tx::sender();
        let modified = arc4::String::from_str("modified");

        let mut g = self.glob.value();
        let mut g0 = g.get(0);
        g0.baz = modified;
        g.set(0, g0);
        self.glob.set(g);

        let mut l = self.loc.value(sender);
        let mut l0 = l.get(0);
        l0.baz = modified;
        l.set(0, l0);
        self.loc.set(sender, l);

        let mut b = self.box_.get();
        let mut b0 = b.get(0);
        b0.baz = modified;
        b.set(0, b0);
        self.box_.set(b);

        let mut m = self.map.get(sender);
        let mut m0 = m.get(0);
        m0.baz = modified;
        m.set(0, m0);
        self.map.set(sender, m);
    }

    #[avm_sdk::method(abi = "get()(uint64,string)[]")]
    pub fn get(&self) -> MyArray {
        let sender = tx::sender();
        let a1 = self.glob.value();
        let a2 = self.loc.value(sender);
        let a3 = self.box_.get();
        let a4 = self.map.get(sender);

        avm_sdk::assert(a1 == a2);
        avm_sdk::assert(a1 == a3);
        avm_sdk::assert(a1 == a4);
        a1
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
