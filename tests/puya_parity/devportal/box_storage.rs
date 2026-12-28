#![no_std]

use avm_sdk::{Array, BoxMap, BoxRef, Bytes, FixedArray, StateBox, String, arc4, global, tx};

pub type StaticInts = FixedArray<arc4::UInt8, 4>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct UserStruct {
    pub name: arc4::String,
    pub id: arc4::UInt64,
    pub asset: arc4::UInt64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InnerStruct {
    pub c: u64,
    pub arr: Array<u64>,
    pub d: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NestedStruct {
    pub a: u64,
    pub inner: InnerStruct,
    pub siblings: Array<InnerStruct>,
    pub b: u64,
}

#[avm_sdk::contract]
pub struct BoxStorage {
    box_int: StateBox<u64>,
    #[state(key = "b")]
    box_dynamic_bytes: StateBox<arc4::DynamicBytes>,
    #[state(key = "BOX_STRING")]
    box_string: StateBox<arc4::String>,
    #[state(key = "BOX_BYTES")]
    box_bytes: StateBox<Bytes>,
    #[state(key_prefix = "")]
    box_map: BoxMap<u64, String>,
    #[state(key_prefix = "users")]
    box_map_struct: BoxMap<arc4::UInt64, UserStruct>,
    box_nested: StateBox<NestedStruct>,
}

fn get_box_map_value_from_key_plus_1(bm: BoxMap<u64, String>, key: u64) -> String {
    bm.get(key + 1)
}

#[avm_sdk::contract]
impl BoxStorage {
    #[avm_sdk::method]
    pub fn get_box(&self) -> u64 {
        self.box_int.get()
    }

    #[avm_sdk::method]
    pub fn get_item_box_map(&self, key: u64) -> String {
        self.box_map.get(key)
    }

    #[avm_sdk::method]
    pub fn get_box_map(&self) -> String {
        self.box_map.get_or(1, String::from_str("default"))
    }

    #[avm_sdk::method]
    pub fn maybe_box(&self) -> (u64, bool) {
        self.box_int.maybe()
    }

    #[avm_sdk::method]
    pub fn maybe_box_map(&self) -> (String, bool) {
        let (mut value, exists) = self.box_map.maybe(1);
        if !exists {
            value = String::empty();
        }
        (value, exists)
    }

    #[avm_sdk::method]
    pub fn get_box_example(&self) -> (u64, Bytes, arc4::String) {
        (
            self.box_int.get(),
            self.box_dynamic_bytes.get().native(),
            self.box_string.get(),
        )
    }

    #[avm_sdk::method(abi = "get_box_map_struct(uint64)(string,uint64,uint64)")]
    pub fn get_box_map_struct(&self, key: arc4::UInt64) -> UserStruct {
        self.box_map_struct.get(key)
    }

    #[avm_sdk::method]
    pub fn read_box_passed_to_subroutine(&self, key: u64) -> String {
        get_box_map_value_from_key_plus_1(self.box_map.as_proxy(), key)
    }

    #[avm_sdk::method]
    pub fn set_box(&self, value: u64) {
        self.box_int.set(value);
    }

    #[avm_sdk::method]
    pub fn set_box_map(&self, key: u64, value: String) {
        self.box_map.set(key, value);
    }

    #[avm_sdk::method(abi = "set_box_map_struct(uint64,(string,uint64,uint64))bool")]
    pub fn set_box_map_struct(&self, key: arc4::UInt64, value: UserStruct) -> bool {
        self.box_map_struct.set(key, value);
        avm_sdk::assert(self.box_map_struct.get(key) == value);
        true
    }

    #[avm_sdk::method]
    pub fn set_box_example(
        &self,
        value_int: u64,
        value_dbytes: arc4::DynamicBytes,
        value_string: arc4::String,
    ) {
        self.box_int.set(value_int);
        self.box_dynamic_bytes.set(value_dbytes);
        self.box_string.set(value_string);
        self.box_bytes.set_raw(value_dbytes.native());
        self.box_int.set(self.box_int.get() + 3);
    }

    #[avm_sdk::method]
    pub fn delete_box(&self) {
        let _ = self.box_int.delete();
        let _ = self.box_dynamic_bytes.delete();
        let _ = self.box_string.delete();
        avm_sdk::assert(self.box_int.get_or(42) == 42);
        avm_sdk::assert(
            self.box_dynamic_bytes
                .get_or(arc4::DynamicBytes::from_slice(b"42"))
                .native()
                == Bytes::from_slice(b"42"),
        );
        avm_sdk::assert(
            self.box_string.get_or(arc4::String::from_str("42")) == arc4::String::from_str("42"),
        );
    }

    #[avm_sdk::method]
    pub fn delete_box_map(&self, key: u64) {
        let _ = self.box_map.delete(key);
    }

    #[avm_sdk::method]
    pub fn box_int_length(&self) -> u64 {
        self.box_int.length_checked()
    }

    #[avm_sdk::method]
    pub fn box_map_length(&self, key: u64) -> u64 {
        if !self.box_map.contains(key) {
            return 0;
        }
        self.box_map.length(key)
    }

    #[avm_sdk::method]
    pub fn box_map_struct_length(&self) -> bool {
        let key = arc4::UInt64::from_u64(0);
        let value = UserStruct {
            name: arc4::String::from_str("testName"),
            id: arc4::UInt64::from_u64(70),
            asset: arc4::UInt64::from_u64(2),
        };
        self.box_map_struct.set(key, value);
        avm_sdk::assert(self.box_map_struct.get(key).to_bytes().len() == value.to_bytes().len());
        avm_sdk::assert(self.box_map_struct.length(key) == value.to_bytes().len());
        true
    }

    #[avm_sdk::method]
    pub fn extract_box(&self) {
        let b = BoxRef::from_bytes_key(String::from_str("blob").as_bytes());
        avm_sdk::assert(b.create(32));
        let sender_bytes = tx::sender().as_bytes();
        let app_address = global::current_application_address().as_bytes();
        let value_3 = Bytes::from_slice(b"hello");
        b.replace(0, sender_bytes);
        b.resize(32 * 2 + value_3.len());
        b.splice(0, 0, app_address);
        b.replace(64, value_3);
        let prefix = b.extract(0, 32 * 2 + value_3.len());
        avm_sdk::assert(prefix == app_address.concat(sender_bytes).concat(value_3));
        let _ = b.delete();
    }

    #[avm_sdk::method]
    pub fn exist_box(&self) -> (bool, bool, bool, bool) {
        (
            self.box_int.exists(),
            self.box_dynamic_bytes.exists(),
            self.box_string.exists(),
            self.box_bytes.exists(),
        )
    }

    #[avm_sdk::method]
    pub fn slice_box(&self) {
        let b0 = BoxRef::from_bytes_key(String::from_str("scratch").as_bytes());
        b0.put(Bytes::from_slice(b"Testing testing 123"));
        avm_sdk::assert(b0.slice(0, 7) == Bytes::from_slice(b"Testing"));
        self.box_string.set(arc4::String::from_str("Hello"));
        avm_sdk::assert(
            avm_sdk::storage::box_extract_clamped(self.box_string.key(), 2, 10)
                == Bytes::from_slice(b"Hello"),
        );
        let _ = b0.delete();
    }

    #[avm_sdk::method]
    pub fn arc4_box(&self) {
        let bd = StateBox::<StaticInts>::from_bytes_key(Bytes::from_slice(b"d"));
        bd.set(StaticInts::from((
            arc4::UInt8::from_u64(0),
            arc4::UInt8::from_u64(1),
            arc4::UInt8::from_u64(2),
            arc4::UInt8::from_u64(3),
        )));
        let v = bd.get();
        avm_sdk::assert(v.get(0).as_u64() == 0);
        avm_sdk::assert(v.get(3).as_u64() == 3);
        let _ = bd.delete();
    }

    #[avm_sdk::method]
    pub fn key_box(&self) -> Bytes {
        self.box_int.key()
    }

    #[avm_sdk::method]
    pub fn key_box_example(&self) {
        avm_sdk::assert(self.box_dynamic_bytes.key() == Bytes::from_slice(b"b"));
        avm_sdk::assert(self.box_string.key() == Bytes::from_slice(b"BOX_STRING"));
        avm_sdk::assert(self.box_bytes.key() == Bytes::from_slice(b"BOX_BYTES"));
    }

    #[avm_sdk::method]
    pub fn box_map_exists(&self, key: u64) -> bool {
        self.box_map.contains(key)
    }

    #[avm_sdk::method]
    pub fn box_map_struct_exists(&self, key: arc4::UInt64) -> bool {
        self.box_map_struct.contains(key)
    }

    #[avm_sdk::method]
    pub fn key_prefix_box_map(&self) -> Bytes {
        self.box_map.key_prefix()
    }

    #[avm_sdk::method]
    pub fn nested_struct_write(&self, value: u64) {
        self.box_nested.set(NestedStruct {
            a: value,
            inner: InnerStruct {
                c: value + 1,
                arr: Array::new(),
                d: value + 2,
            },
            siblings: Array::new(),
            b: value + 3,
        });
        let arr = self.box_nested.field_inner().field_arr();
        let mut i = 0u64;
        while i < 3 {
            arr.append(i);
            i += 1;
        }
    }

    #[avm_sdk::method]
    pub fn nested_struct_sum(&self) -> u64 {
        let mut total = self.box_nested.field_a().get() + self.box_nested.field_b().get();
        let inner = self.box_nested.field_inner();
        total += inner.field_c().get() + inner.field_d().get();
        let arr = inner.field_arr();
        let n = arr.len();
        let mut i = 0u64;
        while i < n {
            total += arr.get_item(i);
            i += 1;
        }
        total
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
