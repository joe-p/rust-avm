#![no_std]

use avm_sdk::{
    Bytes, FixedArray, GlobalState, ImmutableArray, ImmutableFixedArray, ReferenceArray, StateBox,
    String, UInt512, arc4, arc4_struct, contract, log_val, method, selector, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyTuple {
    pub foo: u64,
    pub bar: bool,
    pub baz: bool,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyDynamicSizedTuple {
    pub foo: u64,
    pub bar: String,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TwoBoolTuple {
    pub a: bool,
    pub b: bool,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SevenBoolTuple {
    pub foo: u64,
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub d: bool,
    pub e: bool,
    pub f: bool,
    pub g: bool,
    pub bar: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EightBoolTuple {
    pub foo: u64,
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub d: bool,
    pub e: bool,
    pub f: bool,
    pub g: bool,
    pub h: bool,
    pub bar: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NineBoolTuple {
    pub foo: u64,
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub d: bool,
    pub e: bool,
    pub f: bool,
    pub g: bool,
    pub h: bool,
    pub i: bool,
    pub bar: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyStruct {
    pub foo: u64,
    pub bar: u64,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NativeStruct {
    pub foo: u64,
    pub bar: u64,
}

type NativeStruct3 = ImmutableFixedArray<NativeStruct, 3>;

#[contract]
pub struct ImmutableArrayContract {
    pub a: GlobalState<ImmutableArray<u64>>,
    pub c: GlobalState<ImmutableArray<(u64, u64)>>,
    pub d: GlobalState<ImmutableArray<MyTuple>>,
    pub e: GlobalState<ImmutableArray<(u64, Bytes)>>,
    pub f: GlobalState<ImmutableArray<MyDynamicSizedTuple>>,
    pub g: GlobalState<ImmutableArray<bool>>,
    pub bool2: GlobalState<ImmutableArray<TwoBoolTuple>>,
    pub bool7: GlobalState<ImmutableArray<SevenBoolTuple>>,
    pub bool8: GlobalState<ImmutableArray<EightBoolTuple>>,
    pub bool9: GlobalState<ImmutableArray<NineBoolTuple>>,
    pub imm_fixed_arr: GlobalState<NativeStruct3>,
}

#[contract]
impl ImmutableArrayContract {
    #[method]
    pub fn test_uint64_array(&mut self) {
        let mut arr = ImmutableArray::<u64>::new();
        avm_sdk::assert(arr.is_empty());

        arr = arr.append(42);
        avm_sdk::assert(arr.len() == 1);
        avm_sdk::assert(arr.get_last() == 42);

        arr = add_x(arr, 5);
        avm_sdk::assert(arr.len() == 6);
        avm_sdk::assert(arr.get_last() == 4);

        arr = arr.append(43);
        avm_sdk::assert(arr.len() == 7);
        avm_sdk::assert(arr.get_last() == 43);
        avm_sdk::assert(arr.get(0) == 42);

        arr = pop_x(arr, 3);
        avm_sdk::assert(arr.len() == 4);
        avm_sdk::assert(arr.get_last() == 2);

        arr = add_x(arr, 10);
        avm_sdk::assert(arr.len() == 14);
        avm_sdk::assert(arr.get_last() == 9);

        arr = arr.append(44);
        avm_sdk::assert(arr.len() == 15);
        avm_sdk::assert(arr.get_last() == 44);

        arr = arr.replace(2, 23);
        avm_sdk::assert(arr.len() == 15);
        avm_sdk::assert(arr.get(2) == 23);

        self.a.set(arr);
    }

    #[method]
    pub fn test_biguint_array(&mut self) {
        let mut arr = ImmutableArray::<UInt512>::new();
        avm_sdk::assert(arr.is_empty());

        arr = arr.append(UInt512::from_u64(tx::num_app_args() - 1));
        avm_sdk::assert(arr.len() == 1);
        avm_sdk::assert(arr.get_last() == UInt512::from_u64(0));

        arr = add_xb(arr, 5);
        avm_sdk::assert(arr.len() == 6);
        avm_sdk::assert(arr.get_last() == UInt512::from_u64(4));

        let max_512 = UInt512::from_bytes_unchecked(!Bytes::bzero(64));
        arr = arr.append(max_512 - UInt512::from_u64(tx::num_app_args()));
        avm_sdk::assert(arr.len() == 7);
        avm_sdk::assert(arr.get_last() == max_512 - UInt512::from_u64(1));
        avm_sdk::assert(arr.get(0) == UInt512::from_u64(0));

        arr = arr.append(max_512);
        avm_sdk::assert(arr.len() == 8);
        avm_sdk::assert(arr.get_last() == max_512);
        avm_sdk::assert(arr.get(0) == UInt512::from_u64(0));

        StateBox::<ImmutableArray<UInt512>>::new(b"biguint").set(arr);
    }

    #[method]
    pub fn test_bool_array(&mut self, length: u64) {
        let mut arr = ImmutableArray::<bool>::new();
        avm_sdk::assert(arr.is_empty());

        let mut i = 0u64;
        while i < length {
            arr = arr.append(i == tx::num_app_args());
            i += 1;
        }
        avm_sdk::assert(arr.len() == length);

        if length > 0 {
            avm_sdk::assert(!arr.get(0));
        }
        if length > 1 {
            avm_sdk::assert(!arr.get(1));
        }
        if length > 2 {
            avm_sdk::assert(arr.get(2));
        }
        if length > 3 {
            avm_sdk::assert(!arr.get(length - 1));
        }

        self.g.set(arr);
        if length != 0 {
            arr = arr.pop();
            avm_sdk::assert(arr.len() == length - 1);
        }
    }

    #[method]
    pub fn test_fixed_size_tuple_array(&mut self) {
        let mut arr = ImmutableArray::<(u64, u64)>::new();
        avm_sdk::assert(arr.is_empty());

        let mut i = 0u64;
        while i < 5 {
            arr = arr.append((i + 1, i + 2));
            i += 1;
        }
        avm_sdk::assert(arr.len() == 5);
        avm_sdk::assert(arr.get(0) == (1, 2));
        avm_sdk::assert(arr.get_last() == (5, 6));

        arr = arr.pop();
        avm_sdk::assert(arr.len() == 4);
        avm_sdk::assert(arr.get(0) == (1, 2));
        avm_sdk::assert(arr.get_last() == (4, 5));
        self.c.set(arr);
    }

    #[method]
    pub fn test_fixed_size_named_tuple_array(&mut self) {
        let mut arr = ImmutableArray::<MyTuple>::new();
        avm_sdk::assert(arr.is_empty());

        let mut i = 0u64;
        while i < 5 {
            arr = arr.append(MyTuple {
                foo: i,
                bar: i % 2 == 0,
                baz: (i * 3) % 2 == 0,
            });
            i += 1;
        }
        avm_sdk::assert(arr.len() == 5);
        let first = arr.get(0);
        avm_sdk::assert(first.foo == 0);
        avm_sdk::assert(first.bar);
        avm_sdk::assert(first.baz);
        self.d.set(arr);
    }

    #[method]
    pub fn test_dynamic_sized_tuple_array(&mut self) {
        let mut arr = ImmutableArray::<(u64, Bytes)>::new();
        avm_sdk::assert(arr.is_empty());

        let mut i = 0u64;
        while i < 5 {
            arr = arr.append((i + 1, Bytes::bzero(i)));
            i += 1;
        }
        avm_sdk::assert(arr.len() == 5);
        let mut j = 0u64;
        while j < 5 {
            let item = arr.get(j);
            avm_sdk::assert(item.0 == j + 1);
            avm_sdk::assert(item.1.len() == j);
            j += 1;
        }

        arr = arr.pop();
        avm_sdk::assert(arr.len() == 4);
        avm_sdk::assert(arr.get(0) == (1, Bytes::bzero(0)));
        avm_sdk::assert(arr.get_last() == (4, Bytes::bzero(3)));
        self.e.set(arr);
    }

    #[method]
    pub fn test_dynamic_sized_named_tuple_array(&mut self) {
        let mut arr = ImmutableArray::<MyDynamicSizedTuple>::new();
        avm_sdk::assert(arr.is_empty());

        let mut i = 0u64;
        while i < 5 {
            arr = arr.append(MyDynamicSizedTuple {
                foo: i + 1,
                bar: times(i),
            });
            i += 1;
        }
        avm_sdk::assert(arr.len() == 5);
        let mut j = 0u64;
        while j < 5 {
            let item = arr.get(j);
            avm_sdk::assert(item.foo == j + 1);
            avm_sdk::assert(item.bar == times(j));
            j += 1;
        }

        arr = arr.pop();
        avm_sdk::assert(arr.len() == 4);
        avm_sdk::assert(
            arr.get(0)
                == MyDynamicSizedTuple {
                    foo: 1,
                    bar: String::empty(),
                },
        );
        avm_sdk::assert(
            arr.get_last()
                == MyDynamicSizedTuple {
                    foo: 4,
                    bar: String::from_str("   "),
                },
        );
        self.f.set(arr);
    }

    #[method]
    pub fn test_implicit_conversion_log(&self, arr: ImmutableArray<u64>) {
        log_val(arr);
    }

    #[method]
    pub fn test_implicit_conversion_emit(&self, arr: ImmutableArray<u64>) {
        arc4::emit_raw(selector!("emit_test(uint64[])"), arr);
    }

    #[method]
    pub fn test_nested_array(
        &self,
        arr_to_add: u64,
        mut arr: ImmutableArray<ImmutableArray<u64>>,
    ) -> ImmutableArray<u64> {
        let mut i = 0u64;
        while i < arr_to_add {
            let mut extra = ImmutableArray::<u64>::new();
            let mut j = 0u64;
            while j < i {
                extra = extra.append(j);
                j += 1;
            }
            arr = arr.append(extra);
            i += 1;
        }

        let mut totals = ImmutableArray::<u64>::new();
        for inner_arr in arr {
            totals = totals.append(sum_arr(inner_arr));
        }
        totals
    }

    #[method]
    pub fn test_bit_packed_tuples(&mut self) {
        let mut arr2 = ImmutableArray::<TwoBoolTuple>::new();
        let mut arr7 = ImmutableArray::<SevenBoolTuple>::new();
        let mut arr8 = ImmutableArray::<EightBoolTuple>::new();
        let mut arr9 = ImmutableArray::<NineBoolTuple>::new();
        avm_sdk::assert(arr2.is_empty());
        avm_sdk::assert(arr7.is_empty());
        avm_sdk::assert(arr8.is_empty());
        avm_sdk::assert(arr9.is_empty());

        let mut i = 0u64;
        while i < 5 {
            arr2 = arr2.append(TwoBoolTuple {
                a: i == 0,
                b: i == 1,
            });
            arr7 = arr7.append(SevenBoolTuple {
                foo: i,
                a: i == 0,
                b: i == 1,
                c: i == 2,
                d: i == 3,
                e: i == 4,
                f: i == 5,
                g: i == 6,
                bar: i + 1,
            });
            arr8 = arr8.append(EightBoolTuple {
                foo: i,
                a: i == 0,
                b: i == 1,
                c: i == 2,
                d: i == 3,
                e: i == 4,
                f: i == 5,
                g: i == 6,
                h: i == 7,
                bar: i + 1,
            });
            arr9 = arr9.append(NineBoolTuple {
                foo: i,
                a: i == 0,
                b: i == 1,
                c: i == 2,
                d: i == 3,
                e: i == 4,
                f: i == 5,
                g: i == 6,
                h: i == 7,
                i: i == 8,
                bar: i + 1,
            });
            i += 1;
        }

        avm_sdk::assert(arr2.len() == 5);
        avm_sdk::assert(arr7.len() == 5);
        avm_sdk::assert(arr8.len() == 5);
        avm_sdk::assert(arr9.len() == 5);
        self.bool2.set(arr2);
        self.bool7.set(arr7);
        self.bool8.set(arr8);
        self.bool9.set(arr9);
    }

    #[method(abi = "sum_uints_and_lengths_and_trues(uint64[],bool[],(uint64,bool,bool)[],(uint64,string)[])(uint64,uint64,uint64,uint64)")]
    pub fn sum_uints_and_lengths_and_trues(
        &self,
        arr1: ImmutableArray<u64>,
        arr2: ImmutableArray<bool>,
        arr3: ImmutableArray<MyTuple>,
        arr4: ImmutableArray<MyDynamicSizedTuple>,
    ) -> (u64, u64, u64, u64) {
        let mut sum1 = 0u64;
        let mut sum2 = 0u64;
        let mut sum3 = 0u64;
        let mut sum4 = 0u64;
        for v in arr1 {
            sum1 += v;
        }
        for b in arr2 {
            if b {
                sum2 += 1;
            }
        }
        for tup in arr3 {
            sum3 += tup.foo;
            if tup.bar {
                sum3 += 1;
            }
            if tup.baz {
                sum3 += 1;
            }
        }
        let mut idx = 0u64;
        let len4 = arr4.len();
        while idx < len4 {
            let dyn_tup = arr4.get(idx);
            sum4 += dyn_tup.foo;
            sum4 += dyn_tup.bar.as_bytes().len();
            avm_sdk::assert(dyn_tup.bar.as_bytes().len() == idx);
            idx += 1;
        }
        (sum1, sum2, sum3, sum4)
    }

    #[method]
    pub fn test_uint64_return(&self, append: u64) -> ImmutableArray<u64> {
        let mut arr = ImmutableArray::from((1u64, 2u64, 3u64));
        let mut i = 0u64;
        while i < append {
            arr = arr.append(i);
            i += 1;
        }
        arr
    }

    #[method]
    pub fn test_bool_return(&self, append: u64) -> ImmutableArray<bool> {
        let mut arr = ImmutableArray::from((true, false, true, false, true));
        let mut i = 0u64;
        while i < append {
            arr = arr.append(i % 2 == 0);
            i += 1;
        }
        arr
    }

    #[method(abi = "test_tuple_return(uint64)(uint64,bool,bool)[]")]
    pub fn test_tuple_return(&self, append: u64) -> ImmutableArray<MyTuple> {
        let mut arr = ImmutableArray::from((MyTuple {
            foo: 0,
            bar: true,
            baz: false,
        },));
        let mut i = 0u64;
        while i < append {
            arr = arr.append(MyTuple {
                foo: i,
                bar: i % 2 == 0,
                baz: i % 3 == 0,
            });
            i += 1;
        }
        arr
    }

    #[method(abi = "test_dynamic_tuple_return(uint64)(uint64,string)[]")]
    pub fn test_dynamic_tuple_return(&self, append: u64) -> ImmutableArray<MyDynamicSizedTuple> {
        let mut arr = ImmutableArray::from((MyDynamicSizedTuple {
            foo: 0,
            bar: String::from_str("Hello"),
        },));
        let mut i = 0u64;
        while i < append {
            arr = arr.append(MyDynamicSizedTuple {
                foo: i,
                bar: times(i),
            });
            i += 1;
        }
        arr
    }

    #[method(abi = "test_convert_to_array_and_back((uint64,bool,bool)[],uint64)(uint64,bool,bool)[]")]
    pub fn test_convert_to_array_and_back(
        &self,
        arr: ImmutableArray<MyTuple>,
        append: u64,
    ) -> ImmutableArray<MyTuple> {
        let mut mutable = ReferenceArray::<MyTuple>::new();
        mutable.extend_from_immutable(arr);
        let mut i = 0u64;
        while i < append {
            mutable.push(MyTuple {
                foo: i,
                bar: i % 2 == 0,
                baz: i % 3 == 0,
            });
            i += 1;
        }
        mutable.freeze()
    }

    #[method]
    pub fn test_concat_with_arc4_tuple(&self, arg: (u64, u64)) -> ImmutableArray<u64> {
        let prefix = ImmutableArray::from((1u64, 2u64));
        prefix + ImmutableArray::from(arg)
    }

    #[method]
    pub fn test_concat_with_native_tuple(&self, arg: (u64, u64)) -> ImmutableArray<u64> {
        let prefix = ImmutableArray::from((1u64, 2u64));
        prefix + ImmutableArray::from(arg)
    }

    #[method]
    pub fn test_dynamic_concat_with_arc4_tuple(
        &self,
        arg: (String, String),
    ) -> ImmutableArray<String> {
        let prefix = ImmutableArray::from((String::from_str("a"), String::from_str("b")));
        prefix + ImmutableArray::from(arg)
    }

    #[method]
    pub fn test_dynamic_concat_with_native_tuple(
        &self,
        arg: (String, String),
    ) -> ImmutableArray<String> {
        let prefix = ImmutableArray::from((String::from_str("a"), String::from_str("b")));
        prefix + ImmutableArray::from(arg)
    }

    #[method(abi = "test_concat_immutable_dynamic((uint64,string)[],(uint64,string)[])(uint64,string)[]")]
    pub fn test_concat_immutable_dynamic(
        &self,
        imm1: ImmutableArray<MyDynamicSizedTuple>,
        imm2: ImmutableArray<MyDynamicSizedTuple>,
    ) -> ImmutableArray<MyDynamicSizedTuple> {
        imm1 + imm2
    }

    #[method(abi = "test_immutable_arc4((uint64,uint64)[])(uint64,uint64)[]")]
    pub fn test_immutable_arc4(&self, mut imm: ImmutableArray<MyStruct>) -> ImmutableArray<MyStruct> {
        avm_sdk::assert(!imm.is_empty());
        let last = imm.len() - 1;
        let first = imm.get(0);
        imm = imm.replace(last, first);
        imm
    }

    #[method(abi = "test_imm_fixed_arr()(uint64,uint64)[3]")]
    pub fn test_imm_fixed_arr(&mut self) -> NativeStruct3 {
        let mut arr1 = NativeStruct3::zeroed();
        let struct12 = NativeStruct {
            foo: tx::num_app_args() + 1,
            bar: tx::num_app_args() + 2,
        };
        let arr2 = NativeStruct3::from((struct12, struct12, struct12));
        let arr3 = NativeStruct3::full(struct12);
        avm_sdk::assert(arr1 != arr2);
        avm_sdk::assert(arr2 == arr3);

        let mut i = 0u64;
        while i < 3 {
            arr1 = arr1.replace(i, struct12);
            i += 1;
        }
        avm_sdk::assert(arr1 == arr2);

        for struct_it in arr1 {
            avm_sdk::assert(struct_it == struct12);
        }

        self.imm_fixed_arr.set(arr1);
        avm_sdk::assert(self.imm_fixed_arr.get() == arr2);

        let mut mut_arr = FixedArray::<NativeStruct, 3>::from_immutable(arr1);
        avm_sdk::assert(sum_imm_fixed(mut_arr.freeze()) == 15);

        mut_arr.set(0, NativeStruct { foo: 0, bar: 0 });
        avm_sdk::assert(sum_imm_fixed(mut_arr.freeze()) == 10);

        self.imm_fixed_arr.get()
    }
}

fn sum_imm_fixed(arr: NativeStruct3) -> u64 {
    let mut total = 0u64;
    for item in arr {
        total += item.foo;
        total += item.bar;
    }
    total
}

fn times(n: u64) -> String {
    let mut result = String::empty();
    let mut i = 0u64;
    while i < n {
        result = result.concat(String::from_str(" "));
        i += 1;
    }
    result
}

fn add_x(mut arr: ImmutableArray<u64>, x: u64) -> ImmutableArray<u64> {
    let mut i = 0u64;
    while i < x {
        arr = arr.append(i);
        i += 1;
    }
    arr
}

fn pop_x(mut arr: ImmutableArray<u64>, x: u64) -> ImmutableArray<u64> {
    let mut i = 0u64;
    while i < x {
        arr = arr.pop();
        i += 1;
    }
    arr
}

fn add_xb(mut arr: ImmutableArray<UInt512>, x: u64) -> ImmutableArray<UInt512> {
    let mut i = 0u64;
    while i < x {
        arr = arr.append(UInt512::from_u64(i));
        i += 1;
    }
    arr
}

fn sum_arr(arr: ImmutableArray<u64>) -> u64 {
    let mut total = 0u64;
    for v in arr {
        total += v;
    }
    total
}
