#![no_std]

use avm_sdk::{
    Array, BoxMap, BoxRef, Bytes, FixedArray, FixedBytes, ImmutableFixedArray, StateBox, String,
    arc4, global, size_of, tx,
};

pub type StaticInts = FixedArray<arc4::UInt8, 4>;
pub type Bytes1024 = ImmutableFixedArray<arc4::Byte, 1024>;
pub type ManyInts = FixedArray<u64, 513>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LargeStruct {
    pub a: Bytes1024,
    pub b: Bytes1024,
    pub c: Bytes1024,
    pub d: Bytes1024,
    pub e: u64,
    pub f: Bytes1024,
    pub g: Bytes1024,
    pub h: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct DynamicArrayInAStruct {
    pub a: u64,
    pub arr: Array<u64>,
    pub b: u64,
    pub arr2: Array<u64>,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InnerStruct {
    pub c: u64,
    pub arr_arr: Array<Array<u64>>,
    pub d: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NestedStruct {
    pub a: u64,
    pub inner: InnerStruct,
    pub woah: Array<InnerStruct>,
    pub b: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LargeNestedStruct {
    pub padding: FixedArray<arc4::Byte, 4096>,
    pub nested: NestedStruct,
}

#[avm_sdk::contract]
pub struct BoxContract {
    box_a: StateBox<u64>,
    #[state(key = "b")]
    box_b: StateBox<arc4::DynamicBytes>,
    #[state(key = "BOX_C")]
    box_c: StateBox<arc4::String>,
    box_d: StateBox<Bytes>,
    #[state(key_prefix = "")]
    box_map: BoxMap<u64, String>,
    box_ref: BoxRef,
    box_large: StateBox<LargeStruct>,
    many_ints: StateBox<ManyInts>,
    dynamic_box: StateBox<Array<u64>>,
    dynamic_arr_struct: StateBox<DynamicArrayInAStruct>,
    too_many_bools: StateBox<FixedArray<bool, 33_000>>,
    big_fixed_bytes: StateBox<FixedBytes<5000>>,
    big_bytes: StateBox<Bytes>,
}

fn get_box_value_plus_1(b: StateBox<u64>) -> u64 {
    b.get() + 1
}

fn get_box_ref_length(r: BoxRef) -> u64 {
    r.length()
}

fn get_box_map_value_from_key_plus_1(bm: BoxMap<u64, String>, key: u64) -> String {
    bm.get(key + 1)
}

#[avm_sdk::contract]
impl BoxContract {
    #[avm_sdk::method]
    pub fn set_boxes(&self, a: u64, b: arc4::DynamicBytes, c: arc4::String) {
        avm_sdk::assert(size_of::<ManyInts>() > 4096);
        self.box_a.set(a);
        self.box_b.set(b);
        self.box_c.set(c);
        self.box_d.set_raw(b.native());
        let _ = self.box_large.create();
        self.box_large.field_e().set(42);
        self.box_large
            .replace(size_of::<Bytes1024>() * 4, arc4::UInt64::from_u64(42).as_bytes());

        let b_value = self.box_b.get();
        avm_sdk::assert(self.box_b.get().len() == b_value.len());

        self.box_a.set(self.box_a.get() + 3);

        avm_sdk::assert(self.box_a.length_checked() == 8);
        avm_sdk::assert(self.box_b.length_checked() == b.as_bytes().len());
        avm_sdk::assert(self.box_c.length_checked() == c.as_bytes().len());
        avm_sdk::assert(self.box_d.length_checked() == b.native().len());

        let box_c_bytes = self.box_c.get().as_bytes();
        let c_bytes = c.as_bytes();
        avm_sdk::assert(box_c_bytes.get_byte(0) == c_bytes.get_byte(0));
        avm_sdk::assert(
            box_c_bytes.get_byte(box_c_bytes.len() - 1) == c_bytes.get_byte(c_bytes.len() - 1),
        );
        avm_sdk::assert(
            box_c_bytes.extract(0, box_c_bytes.len() - 1)
                == c_bytes.extract(0, c_bytes.len() - 1),
        );
        avm_sdk::assert(box_c_bytes.extract(0, 2) == c_bytes.extract(0, 2));

        let box_d_val = self.box_d.get_raw();
        let b_nat = b.native();
        avm_sdk::assert(box_d_val.get_byte(0) == b_nat.get_byte(0));
        avm_sdk::assert(
            box_d_val.get_byte(box_d_val.len() - 1) == b_nat.get_byte(b_nat.len() - 1),
        );
        avm_sdk::assert(
            box_d_val.extract(0, box_d_val.len() - 1) == b_nat.extract(0, b_nat.len() - 1),
        );
        avm_sdk::assert(
            self.box_d.slice(0, 5)
                == avm_sdk::storage::box_extract_clamped(self.box_d.key(), 0, 5),
        );
        avm_sdk::assert(box_d_val.extract(0, 2) == b_nat.extract(0, 2));

        avm_sdk::assert(self.box_large.length_checked() == size_of::<LargeStruct>());
    }

    #[avm_sdk::method]
    pub fn check_keys(&self) {
        avm_sdk::assert(self.box_a.key() == Bytes::from_slice(b"box_a"));
        avm_sdk::assert(self.box_b.key() == Bytes::from_slice(b"b"));
        avm_sdk::assert(self.box_c.key() == Bytes::from_slice(b"BOX_C"));
        avm_sdk::assert(self.box_large.key() == Bytes::from_slice(b"box_large"));
    }

    #[avm_sdk::method]
    pub fn create_many_ints(&self) {
        let _ = self.many_ints.create();
    }

    #[avm_sdk::method]
    pub fn set_many_ints(&self, index: u64, value: u64) {
        self.many_ints.as_view().set_item(index, value);
    }

    #[avm_sdk::method]
    pub fn create_big_fixed_bytes(&self) {
        let _ = self.big_fixed_bytes.create();
    }

    #[avm_sdk::method]
    pub fn update_big_fixed_bytes(&self, start_index: u64, value: Bytes) {
        self.big_fixed_bytes.splice(start_index, value.len(), value);
    }

    #[avm_sdk::method]
    pub fn assert_big_fixed_bytes(&self, index: u64, value: Bytes) {
        avm_sdk::assert(self.big_fixed_bytes.extract(index, 1) == value);
    }

    #[avm_sdk::method]
    pub fn slice_big_fixed_bytes(&self, start: u64, end: u64) -> Bytes {
        avm_sdk::storage::box_extract_clamped(self.big_fixed_bytes.key(), start, end)
    }

    #[avm_sdk::method]
    pub fn create_big_bytes(&self, size: u64) {
        let _ = self.big_bytes.create_with_size(size);
    }

    #[avm_sdk::method]
    pub fn update_big_bytes(&self, start_index: u64, value: Bytes) {
        self.big_bytes.splice(start_index, value.len(), value);
    }

    #[avm_sdk::method]
    pub fn assert_big_bytes(&self, index: u64, value: Bytes) {
        avm_sdk::assert(self.big_bytes.extract(index, 1) == value);
    }

    #[avm_sdk::method]
    pub fn slice_big_bytes(&self, start: u64, end: u64) -> Bytes {
        self.big_bytes.slice(start, end)
    }

    #[avm_sdk::method]
    pub fn sum_many_ints(&self) -> u64 {
        avm_sdk::ensure_budget(10_500);
        let mut total = 0u64;
        let view = self.many_ints.as_view();
        let mut i = 0u64;
        while i < 513 {
            total += view.get_item(i);
            i += 1;
        }
        total
    }

    #[avm_sdk::method]
    pub fn delete_boxes(&self) {
        let _ = self.box_a.delete();
        let _ = self.box_b.delete();
        let _ = self.box_c.delete();
        avm_sdk::assert(self.box_a.get_or(42) == 42);
        avm_sdk::assert(
            self.box_b
                .get_or(arc4::DynamicBytes::from_slice(b"42"))
                .native()
                == Bytes::from_slice(b"42"),
        );
        avm_sdk::assert(
            self.box_c.get_or(arc4::String::from_str("42")) == arc4::String::from_str("42"),
        );
        let (a, a_exists) = self.box_a.maybe();
        avm_sdk::assert(!a_exists);
        avm_sdk::assert(a == 0);
        let _ = self.box_large.delete();
    }

    #[avm_sdk::method]
    pub fn indirect_extract_and_replace(&self) {
        let e = self.box_large.field_e().get();
        self.box_large.field_e().set(e + 1);
    }

    #[avm_sdk::method]
    pub fn read_boxes(&self) -> (u64, Bytes, arc4::String, u64) {
        (
            get_box_value_plus_1(self.box_a.as_proxy()) - 1,
            self.box_b.get().native(),
            self.box_c.get(),
            self.box_large.field_e().get(),
        )
    }

    #[avm_sdk::method]
    pub fn boxes_exist(&self) -> (bool, bool, bool, bool) {
        (
            self.box_a.exists(),
            self.box_b.exists(),
            self.box_c.exists(),
            self.box_large.exists(),
        )
    }

    #[avm_sdk::method]
    pub fn create_dynamic_arr_struct(&self) {
        self.dynamic_arr_struct.set(DynamicArrayInAStruct {
            a: tx::num_app_args(),
            arr: Array::new(),
            b: tx::num_app_args() * 2,
            arr2: Array::new(),
        });
    }

    #[avm_sdk::method]
    pub fn delete_dynamic_arr_struct(&self) {
        let _ = self.dynamic_arr_struct.delete();
    }

    #[avm_sdk::method]
    pub fn append_dynamic_arr_struct(&self, times: u64) -> u64 {
        let arr = self.dynamic_arr_struct.field_arr();
        let mut i = 0u64;
        while i < times {
            arr.append(i);
            i += 1;
        }
        arr.len()
    }

    #[avm_sdk::method]
    pub fn pop_dynamic_arr_struct(&self, times: u64) -> u64 {
        let arr = self.dynamic_arr_struct.field_arr();
        let mut i = 0u64;
        while i < times {
            let _ = arr.pop();
            i += 1;
        }
        arr.len()
    }

    #[avm_sdk::method(abi = "set_nested_struct((uint64,(uint64,uint64[][],uint64),(uint64,uint64[][],uint64)[],uint64))void")]
    pub fn set_nested_struct(&self, s: NestedStruct) {
        let b = StateBox::<LargeNestedStruct>::new(b"box");
        avm_sdk::assert(s.a != 0);
        let struct_bytes = tx::app_arg(1);
        let struct_size = struct_bytes.len();
        let tail_offset = 4096u64 + 2;
        let _ = b.create_with_size(tail_offset + struct_size);
        b.replace(
            tail_offset - 2,
            arc4::UInt16::from_u64(tail_offset).as_bytes(),
        );
        b.replace(tail_offset, struct_bytes);
    }

    #[avm_sdk::method]
    pub fn nested_write(&self, index: u64, value: u64) {
        let b = StateBox::<LargeNestedStruct>::new(b"box");
        let nested = b.field_nested();
        nested.field_a().set(value);
        nested.field_b().set(value + 1);
        let inner = nested.field_inner();
        inner.field_arr_arr().at_dyn(index).set_item(index, value + 2);
        inner.field_c().set(value + 3);
        inner.field_d().set(value + 4);
        nested
            .field_woah()
            .at_dyn(index)
            .field_arr_arr()
            .at_dyn(index)
            .set_item(index, value + 5);
    }

    #[avm_sdk::method]
    pub fn nested_read(&self, i1: u64, i2: u64, i3: u64) -> u64 {
        let b = StateBox::<LargeNestedStruct>::new(b"box");
        let nested = b.field_nested();
        let a = nested.field_a().get();
        let bv = nested.field_b().get();
        let inner = nested.field_inner();
        let arr_arr = inner.field_arr_arr().at_dyn(i1).get_item(i2);
        let c = inner.field_c().get();
        let d = inner.field_d().get();
        let woah_arr_arr = nested
            .field_woah()
            .at_dyn(i1)
            .field_arr_arr()
            .at_dyn(i2)
            .get_item(i3);
        a + bv + arr_arr + c + d + woah_arr_arr
    }

    #[avm_sdk::method]
    pub fn sum_dynamic_arr_struct(&self) -> u64 {
        let a = self.dynamic_arr_struct.field_a().get();
        let b = self.dynamic_arr_struct.field_b().get();
        avm_sdk::assert(a == 1);
        avm_sdk::assert(b == 2);
        let mut total = a + b;
        let arr = self.dynamic_arr_struct.field_arr();
        let mut i = 0u64;
        let n1 = arr.len();
        while i < n1 {
            total += arr.get_item(i);
            i += 1;
        }
        let arr2 = self.dynamic_arr_struct.field_arr2();
        let mut j = 0u64;
        let n2 = arr2.len();
        while j < n2 {
            total += arr2.get_item(j);
            j += 1;
        }
        total
    }

    #[avm_sdk::method]
    pub fn create_bools(&self) {
        let _ = self.too_many_bools.create();
    }

    #[avm_sdk::method]
    pub fn set_bool(&self, index: u64, value: bool) {
        self.too_many_bools.as_view().set_item(index, value);
    }

    #[avm_sdk::method]
    pub fn sum_bools(&self, stop_at_total: u64) -> u64 {
        let mut total = 0u64;
        let view = self.too_many_bools.as_view();
        let mut i = 0u64;
        while i < 33_000 {
            if view.get_item(i) {
                total += 1;
            }
            if total == stop_at_total {
                break;
            }
            i += 1;
        }
        total
    }

    #[avm_sdk::method]
    pub fn create_dynamic_box(&self) {
        self.dynamic_box.set(Array::new());
    }

    #[avm_sdk::method]
    pub fn delete_dynamic_box(&self) {
        let _ = self.dynamic_box.delete();
    }

    #[avm_sdk::method]
    pub fn append_dynamic_box(&self, times: u64) -> u64 {
        let view = self.dynamic_box.as_view();
        let mut i = 0u64;
        while i < times {
            view.append(i);
            i += 1;
        }
        view.len()
    }

    #[avm_sdk::method]
    pub fn pop_dynamic_box(&self, times: u64) -> u64 {
        let view = self.dynamic_box.as_view();
        let mut i = 0u64;
        while i < times {
            let _ = view.pop();
            i += 1;
        }
        view.len()
    }

    #[avm_sdk::method]
    pub fn sum_dynamic_box(&self) -> u64 {
        let view = self.dynamic_box.as_view();
        let mut total = 0u64;
        let n = view.len();
        let mut i = 0u64;
        while i < n {
            total += view.get_item(i);
            i += 1;
        }
        total
    }

    #[avm_sdk::method]
    pub fn write_dynamic_box(&self, index: u64, value: u64) {
        self.dynamic_box.as_view().set_item(index, value);
    }

    #[avm_sdk::method]
    pub fn write_dynamic_arr_struct(&self, index: u64, value: u64) {
        self.dynamic_arr_struct.field_arr().set_item(index, value);
    }

    #[avm_sdk::method]
    pub fn slice_box(&self) {
        let box_0 = BoxRef::from_bytes_key(String::from_str("0").as_bytes());
        box_0.put(Bytes::from_slice(b"Testing testing 123"));
        avm_sdk::assert(box_0.slice(0, 7) == Bytes::from_slice(b"Testing"));

        self.box_c.set(arc4::String::from_str("Hello"));
        avm_sdk::assert(
            avm_sdk::storage::box_extract_clamped(self.box_c.key(), 2, 10)
                == Bytes::from_slice(b"Hello"),
        );
    }

    #[avm_sdk::method]
    pub fn arc4_box(&self) {
        let box_d = StateBox::<StaticInts>::from_bytes_key(Bytes::from_slice(b"d"));
        box_d.set(StaticInts::from((
            arc4::UInt8::from_u64(0),
            arc4::UInt8::from_u64(1),
            arc4::UInt8::from_u64(2),
            arc4::UInt8::from_u64(3),
        )));
        let v = box_d.get();
        avm_sdk::assert(v.get(0).as_u64() == 0);
        avm_sdk::assert(v.get(1).as_u64() == 1);
        avm_sdk::assert(v.get(2).as_u64() == 2);
        avm_sdk::assert(v.get(3).as_u64() == 3);
    }

    #[avm_sdk::method]
    pub fn test_box_ref(&self) {
        let box_ref = BoxRef::new(b"blob");
        avm_sdk::assert(!box_ref.exists());
        let box_ref = BoxRef::from_bytes_key(Bytes::from_slice(b"blob"));
        avm_sdk::assert(!box_ref.exists());
        let box_ref = BoxRef::from_bytes_key(String::from_str("blob").as_bytes());
        avm_sdk::assert(!box_ref.exists());

        avm_sdk::assert(box_ref.create(32));
        avm_sdk::assert(box_ref.exists());

        let sender_bytes = tx::sender().as_bytes();
        let app_address = global::current_application_address().as_bytes();
        let value_3 = Bytes::from_slice(b"hello");
        box_ref.replace(0, sender_bytes);
        box_ref.resize(8000);
        box_ref.splice(0, 0, app_address);
        box_ref.replace(64, value_3);
        let prefix = box_ref.extract(0, 32 * 2 + value_3.len());
        avm_sdk::assert(prefix == app_address.concat(sender_bytes).concat(value_3));

        let _ = box_ref.delete();
        avm_sdk::assert(box_ref.key() == Bytes::from_slice(b"blob"));

        let (val, exists) = box_ref.maybe();
        avm_sdk::assert(!exists);
        avm_sdk::assert(val == Bytes::empty());
        avm_sdk::assert(box_ref.get_or(sender_bytes) == sender_bytes);

        box_ref.put(sender_bytes.concat(app_address));
        avm_sdk::assert(box_ref.exists());
        avm_sdk::assert(box_ref.length() == 64);
        avm_sdk::assert(get_box_ref_length(box_ref) == 64);

        let _ = self.box_ref.create(32);
        avm_sdk::assert(self.box_ref.exists());
        let _ = self.box_ref.delete();
    }

    #[avm_sdk::method]
    pub fn box_map_test(&self) {
        let key_0 = 0u64;
        let key_1 = 1u64;
        let value = String::from_str("Hmmmmm");
        self.box_map.set(key_0, value);
        let box_0 = self.box_map.box_at(key_0);

        avm_sdk::assert(self.box_map.get(key_0).as_bytes().len() == value.as_bytes().len());
        avm_sdk::assert(self.box_map.get(key_0).as_bytes().len() == box_0.length_checked());
        avm_sdk::assert(self.box_map.length(key_0) == value.as_bytes().len());

        avm_sdk::assert(
            self.box_map.get_or(key_1, String::from_str("default")) == String::from_str("default"),
        );
        let (_v, exists) = self.box_map.maybe(key_1);
        avm_sdk::assert(!exists);
        avm_sdk::assert(self.box_map.contains(key_0));
        avm_sdk::assert(self.box_map.key_prefix() == Bytes::empty());

        let tmp_box_map = BoxMap::<u64, String>::from_bytes_prefix(Bytes::empty());
        tmp_box_map.set(key_1, String::from_str("hello"));
        avm_sdk::assert(
            get_box_map_value_from_key_plus_1(tmp_box_map, 0) == String::from_str("hello"),
        );
        let _ = tmp_box_map.delete(key_1);
    }

    #[avm_sdk::method]
    pub fn box_map_set(&self, key: u64, value: String) {
        self.box_map.set(key, value);
    }

    #[avm_sdk::method]
    pub fn box_map_get(&self, key: u64) -> String {
        self.box_map.get(key)
    }

    #[avm_sdk::method]
    pub fn box_map_del(&self, key: u64) {
        let _ = self.box_map.delete(key);
    }

    #[avm_sdk::method]
    pub fn box_map_exists(&self, key: u64) -> bool {
        self.box_map.exists(key)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
