#![no_std]

use avm_sdk::{
    Address, AppId, Array, FixedArray, StateBox, arc4_struct, contract, global, method, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NamedTup {
    pub a: u64,
    pub b: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TupBag {
    pub count: u64,
    pub items: FixedArray<NamedTup, 8>,
    pub owner: Address,
    pub app: AppId,
    pub too_big: FixedArray<u8, 4096>,
    pub bootstrapped: bool,
}

#[contract]
pub struct Case2WithImmStruct {
    pub tup_bag: StateBox<TupBag>,
}

#[contract]
impl Case2WithImmStruct {
    #[method]
    pub fn create_box(&mut self) {
        avm_sdk::assert(self.tup_bag.create());
        self.tup_bag.write_at(TupBag::offset_owner, tx::sender());
        self.tup_bag
            .write_at(TupBag::offset_app, global::current_application_id());
        self.tup_bag
            .write_bool_at(TupBag::offset_bootstrapped, 0, true);
    }

    #[method]
    pub fn num_tups(&self) -> u64 {
        self.tup_bag.read_at::<u64>(TupBag::offset_count)
    }

    #[method(abi = "add_tup((uint64,uint64))void")]
    pub fn add_tup(&mut self, tup: NamedTup) {
        self.check_owner();
        let count = self.tup_bag.read_at::<u64>(TupBag::offset_count);
        avm_sdk::assert(count < 8);
        self.tup_bag
            .write_at(TupBag::offset_items + count * NamedTup::ENCODED_SIZE, tup);
        self.tup_bag.write_at(TupBag::offset_count, count + 1);
    }

    #[method(abi = "get_tup(uint64)(uint64,uint64)")]
    pub fn get_tup(&self, index: u64) -> NamedTup {
        let count = self.tup_bag.read_at::<u64>(TupBag::offset_count);
        avm_sdk::assert(index < count);
        self.tup_bag
            .read_at::<NamedTup>(TupBag::offset_items + index * NamedTup::ENCODED_SIZE)
    }

    #[method]
    pub fn sum(&self) -> u64 {
        let count = self.tup_bag.read_at::<u64>(TupBag::offset_count);
        let mut total = 0u64;
        let mut i = 0u64;
        while i < count {
            let tup = self
                .tup_bag
                .read_at::<NamedTup>(TupBag::offset_items + i * NamedTup::ENCODED_SIZE);
            total += tup.a;
            total += tup.b;
            i += 1;
        }
        total
    }

    #[method(abi = "add_many_tups((uint64,uint64)[])void")]
    pub fn add_many_tups(&mut self, tups: Array<NamedTup>) {
        for tup in tups {
            self.add_tup(tup);
        }
    }

    #[method(abi = "add_fixed_tups((uint64,uint64)[3])void")]
    pub fn add_fixed_tups(&mut self, tups: FixedArray<NamedTup, 3>) {
        for tup in tups {
            self.add_tup(tup);
        }
    }

    #[method]
    pub fn set_a(&mut self, a: u64) {
        self.check_owner();
        let count = self.tup_bag.read_at::<u64>(TupBag::offset_count);
        let mut i = 0u64;
        while i < count {
            let off = TupBag::offset_items + i * NamedTup::ENCODED_SIZE;
            let tup = self.tup_bag.read_at::<NamedTup>(off);
            self.tup_bag.write_at(off, NamedTup { a, b: tup.b });
            i += 1;
        }
    }

    #[method]
    pub fn set_b(&mut self, b: u64) {
        self.check_owner();
        let count = self.tup_bag.read_at::<u64>(TupBag::offset_count);
        let mut i = 0u64;
        while i < count {
            let off = TupBag::offset_items + i * NamedTup::ENCODED_SIZE;
            let tup = self.tup_bag.read_at::<NamedTup>(off);
            self.tup_bag.write_at(off, NamedTup { a: tup.a, b });
            i += 1;
        }
    }

    #[method(abi = "get_3_tups(uint64)(uint64,uint64)[3]")]
    pub fn get_3_tups(&self, start: u64) -> FixedArray<NamedTup, 3> {
        let count = self.tup_bag.read_at::<u64>(TupBag::offset_count);
        avm_sdk::assert(count >= start + 3);
        let items = self
            .tup_bag
            .read_at::<FixedArray<NamedTup, 8>>(TupBag::offset_items);
        FixedArray::from((items.get(start), items.get(start + 1), items.get(start + 2)))
    }

    #[method(abi = "get_all_tups()(uint64,uint64)[]")]
    pub fn get_all_tups(&self) -> Array<NamedTup> {
        let mut result = Array::<NamedTup>::new();
        let count = self.tup_bag.read_at::<u64>(TupBag::offset_count);
        let items = self
            .tup_bag
            .read_at::<FixedArray<NamedTup, 8>>(TupBag::offset_items);
        let mut i = 0u64;
        while i < count {
            result.push(items.get(i));
            i += 1;
        }
        result
    }

    fn check_owner(&self) {
        avm_sdk::assert(self.tup_bag.read_bool_at(TupBag::offset_bootstrapped, 0));
        avm_sdk::assert(self.tup_bag.read_at::<Address>(TupBag::offset_owner) == tx::sender());
        avm_sdk::assert(
            self.tup_bag.read_at::<AppId>(TupBag::offset_app) == global::current_application_id(),
        );
    }
}
