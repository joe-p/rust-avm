#![no_std]

use avm_sdk::{
    Address, Array, AssetId, BoxMap, Bytes, FixedArray, GlobalState, ImmutableArray,
    ImmutableFixedArray, LocalState, ReferenceArray, StateBox, String, arc4_struct, bare, contract,
    method, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

type BigBytes = FixedArray<u8, 2048>;
type FixedUInt64Of3 = FixedArray<u64, 3>;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FixedStruct {
    pub a: u64,
    pub b: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Payment {
    pub receiver: Address,
    pub asset: AssetId,
    pub amt: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NamedTup {
    pub a: u64,
    pub b: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NestedStruct {
    pub fixed_a: FixedStruct,
    pub fixed_b: FixedStruct,
    pub tup: NamedTup,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LargeFixedStruct {
    pub fixed_a: FixedStruct,
    pub big_bytes: BigBytes,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct DynamicStruct {
    pub a: u64,
    pub b: u64,
    pub c: Bytes,
    pub d: String,
    pub e: Array<u8>,
}

#[contract]
pub struct Contract {
    pub nested: GlobalState<NestedStruct>,
    #[state(key = "p")]
    pub nested_proxy: GlobalState<NestedStruct>,
    #[state(key = "l")]
    pub nested_local: LocalState<NestedStruct>,
    #[state(key = "box")]
    pub box_val: StateBox<LargeFixedStruct>,
    pub box_map: BoxMap<u64, LargeFixedStruct>,
    pub dyn_state: GlobalState<DynamicStruct>,
    pub num_payments: GlobalState<u64>,
    pub payments: GlobalState<FixedArray<Payment, 2>>,
    pub arr: GlobalState<Array<FixedStruct>>,
}

#[contract]
impl Contract {
    #[bare(create)]
    pub fn on_create(&mut self) {
        let n = tx::num_app_args();
        self.nested.set(NestedStruct {
            fixed_a: FixedStruct { a: n, b: n },
            fixed_b: FixedStruct { a: n + 1, b: n + 1 },
            tup: NamedTup { a: n + 1, b: n + 1 },
        });
        self.dyn_state.set(DynamicStruct {
            a: n,
            b: n,
            c: Bytes::empty(),
            d: String::empty(),
            e: Array::new(),
        });
        self.num_payments.set(0);
        self.payments.set(FixedArray::<Payment, 2>::zeroed());
    }

    #[method]
    pub fn test_imm_fixed_array(&self) {
        let ok = FixedArray::<u64, 2>::full(0);
        let ok2 = ImmutableFixedArray::from_fixed(ok);
        avm_sdk::assert(ok.freeze() == ok2);
    }

    #[method]
    pub fn fixed_initialize(&self) {
        let mut arr_3 = FixedUInt64Of3::zeroed();
        arr_3.set(0, 0);
        arr_3.set(1, 1);
        arr_3.set(2, 2);

        let arr_3_from_tuple = FixedUInt64Of3::from((0u64, 1u64, 2u64));
        avm_sdk::assert(arr_3 == arr_3_from_tuple);

        let arr_3_from_full = FixedUInt64Of3::full(1);
        avm_sdk::assert(arr_3_from_full.get(0) == 1);
        avm_sdk::assert(arr_3_from_full.get(1) == 1);
        avm_sdk::assert(arr_3_from_full.get(2) == 1);

        let arr_3_from_fixed = arr_3.copy();
        avm_sdk::assert(arr_3 == arr_3_from_fixed);

        let dynamic_arr = Array::from((0u64, 1u64, 2u64));
        avm_sdk::assert(arr_3 == FixedUInt64Of3::from_array(dynamic_arr));

        let from_arc4 = FixedUInt64Of3::from((0u64, 1u64, 2u64));
        avm_sdk::assert(arr_3 == from_arc4);
    }

    #[method(abi = "add_payment((address,uint64,uint64))void")]
    pub fn add_payment(&mut self, pay: Payment) {
        let num = self.num_payments.get();
        let mut pays = self.payments.get();
        avm_sdk::assert(num < pays.len());
        pays.set(num, pay);
        self.payments.set(pays);
        self.num_payments.set(num + 1);
    }

    #[method]
    pub fn increment_payment(&mut self, index: u64, amt: u64) {
        avm_sdk::assert(index < self.num_payments.get());
        let mut pays = self.payments.get();
        let mut p = pays.get(index);
        p.amt += amt;
        pays.set(index, p);
        self.payments.set(pays);
    }

    #[method]
    pub fn create_storage(&mut self, box_key: u64) {
        let nested = self.nested.get();
        self.nested_proxy.set(nested);
        self.nested_local.set(tx::sender(), nested);
        avm_sdk::assert(self.box_val.create());
        self.box_map
            .write_at(box_key, LargeFixedStruct::offset_fixed_a, nested.fixed_a);
    }

    #[method(abi = "local_struct()(address,uint64,uint64)")]
    pub fn local_struct(&self) -> Payment {
        let mut a = Payment {
            receiver: tx::sender(),
            asset: AssetId(1234),
            amt: 567,
        };
        let (foo, bar, baz) = (a.receiver, a.asset, a.amt);
        avm_sdk::assert(!foo.as_bytes().is_empty());
        avm_sdk::assert(bar.0 != 0);
        avm_sdk::assert(baz != 0);
        do_something(&mut a);
        a
    }

    #[method]
    pub fn delete_storage(&mut self, box_key: u64) {
        self.nested_proxy.delete();
        self.nested_local.delete(tx::sender());
        let _ = self.box_val.delete();
        let _ = self.box_map.delete(box_key);
    }

    #[method(abi = "struct_arg(uint64,(uint64,uint64))void")]
    pub fn struct_arg(&mut self, box_key: u64, a: FixedStruct) {
        let mut n = self.nested.get();
        n.fixed_a = a;
        self.nested.set(n);

        let mut np = self.nested_proxy.get();
        np.fixed_a = a;
        self.nested_proxy.set(np);

        let mut nl = self.nested_local.get(tx::sender());
        nl.fixed_a = a;
        self.nested_local.set(tx::sender(), nl);

        self.box_val
            .write_at(LargeFixedStruct::offset_fixed_a, a);
        self.box_map
            .write_at(box_key, LargeFixedStruct::offset_fixed_a, a);
    }

    #[method(abi = "struct_return()(uint64,uint64)")]
    pub fn struct_return(&self) -> FixedStruct {
        self.nested.get().fixed_a
    }

    #[method(abi = "tup_return()(uint64,uint64)")]
    pub fn tup_return(&self) -> NamedTup {
        self.nested.get().tup
    }

    #[method]
    pub fn calculate_sum(&self) -> u64 {
        let nested = self.nested.get();
        let mut result = add(nested.fixed_a) + add(nested.fixed_b);
        if result < 100 {
            result += nested.tup.a;
            result += nested.tup.b;
        }
        result
    }

    #[method(abi = "test_arr((uint64,uint64)[])(uint64,uint64)[]")]
    pub fn test_arr(&mut self, arr: Array<FixedStruct>) -> Array<FixedStruct> {
        avm_sdk::assert(arr.is_empty());

        let mut arr2 = arr.copy();
        avm_sdk::assert(arr == arr2);

        let arr3 = arr2.copy();
        avm_sdk::assert(arr == arr3);

        let mut arr4 = ReferenceArray::<FixedStruct>::new();
        arr4.extend_from_array(arr);
        avm_sdk::assert(arr.len() == arr4.len());

        let arr5 = Array::from_ref(arr4);
        avm_sdk::assert(arr == arr5);

        let imm_arr = arr.freeze();
        let arr6 = Array::from_immutable(imm_arr);
        avm_sdk::assert(arr == arr6);

        let fixed_struct = FixedStruct {
            a: tx::num_app_args() + 1,
            b: tx::num_app_args() + 2,
        };
        arr2.push(fixed_struct);
        avm_sdk::assert(arr2.len() == 1);
        avm_sdk::assert(sum_frozen_arr(arr2.freeze()) == 7);
        avm_sdk::assert(arr != arr2);

        let arr7 = Array::from((arr2.get(0),));
        avm_sdk::assert(arr2 == arr7);

        let mut arr8 = Array::<FixedStruct>::new();
        arr8.extend(arr2);
        avm_sdk::assert(arr2 == arr8);

        arr2 = Array::<FixedStruct>::new();
        if !arr2.is_empty() {
            avm_sdk::assert(arr2.len() == arr8.len());
        }

        let mut i = 0u64;
        while i < 3 {
            arr2.push(fixed_struct);
            i += 1;
        }
        avm_sdk::assert(arr2.len() == 3);

        let frozen1 = arr2.freeze();
        avm_sdk::assert(sum_frozen_arr(frozen1) == 21);

        let _ = arr2.pop();
        let mut frozen2 = arr2.freeze();
        avm_sdk::assert(sum_frozen_arr(frozen1) == 21);
        avm_sdk::assert(sum_frozen_arr(frozen2) == 14);
        frozen2 = frozen2 + frozen2;
        avm_sdk::assert(sum_frozen_arr(frozen2) == 28);

        self.arr.set(arr2.copy());
        avm_sdk::assert(self.arr.get() == arr2);

        let mut arr11 = ReferenceArray::<FixedStruct>::new();
        avm_sdk::assert(arr11.is_empty());
        arr11.push(fixed_struct);
        avm_sdk::assert(!arr11.is_empty());

        self.arr.get()
    }

    #[method(abi = "test_match_struct((uint64,uint64))bool")]
    pub fn test_match_struct(&self, arg: FixedStruct) -> bool {
        matches!(arg, FixedStruct { a: 1, b: 2 })
    }
}

fn sum_frozen_arr(arr: ImmutableArray<FixedStruct>) -> u64 {
    let mut total = 0u64;
    for element in arr {
        total += element.a;
        total += element.b;
    }
    total
}

fn add(val: FixedStruct) -> u64 {
    val.a + val.b
}

#[inline(never)]
fn do_something(_pay: &mut Payment) {}
