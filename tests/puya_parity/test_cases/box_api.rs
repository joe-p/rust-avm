#![no_std]

use puya_sdk::{Array, Box, BoxMap, Bytes, assert};

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Item {
    pub count: u64,
    pub flag: bool,
}

#[puya_sdk::contract]
pub struct BoxApiContract {
    #[state(key = "bytes")]
    bytes_box: Box<Bytes>,
    #[state(key = "num")]
    num_box: Box<u64>,
    #[state(key = "item")]
    item_box: Box<Item>,
    #[state(key = "arr")]
    arr_box: Box<Array<u64>>,
    #[state(key_prefix = "m")]
    item_map: BoxMap<u64, Item>,
    #[state(key_prefix = "d")]
    bytes_map: BoxMap<u64, Bytes>,
}

#[puya_sdk::contract]
impl BoxApiContract {
    #[puya_sdk::method]
    pub fn bytes_box_round_trip(&self) {
        let payload = Bytes::from_slice(b"abc");
        assert(self.bytes_box.create(payload.len()));
        self.bytes_box.set(payload);
        assert(self.bytes_box.exists());
        assert(self.bytes_box.length() == 3);
        assert(self.bytes_box.value() == payload);
        assert(self.bytes_box.get() == payload);
        assert(self.bytes_box.get_raw() == payload);
        self.bytes_box.replace(1, Bytes::from_slice(b"Z"));
        assert(self.bytes_box.value() == Bytes::from_slice(b"aZc"));
        self.bytes_box.splice(1, 1, Bytes::from_slice(b"YZ"));
        assert(self.bytes_box.length() == 4);
        assert(self.bytes_box.value() == Bytes::from_slice(b"aYZc"));
        assert(self.bytes_box.extract(1, 2) == Bytes::from_slice(b"YZ"));
        assert(self.bytes_box.slice(1, 3) == Bytes::from_slice(b"YZ"));
        // Dynamic overwrite (box_del + box_put) of a differently-sized payload.
        self.bytes_box.set(Bytes::from_slice(b"hello"));
        assert(self.bytes_box.length() == 5);
        assert(self.bytes_box.value() == Bytes::from_slice(b"hello"));
        self.bytes_box.set_raw(Bytes::from_slice(b"raw"));
        assert(self.bytes_box.get_raw() == Bytes::from_slice(b"raw"));
        assert(self.bytes_box.maybe_raw().0 == Bytes::from_slice(b"raw"));
        assert(self.bytes_box.get_raw_or(Bytes::empty()) == Bytes::from_slice(b"raw"));
        self.bytes_box.resize(8);
        assert(self.bytes_box.length_maybe() == (8, true));
        assert(self.bytes_box.delete());
        assert(!self.bytes_box.exists());
        assert(self.bytes_box.get_raw_or(Bytes::from_slice(b"d")) == Bytes::from_slice(b"d"));
    }

    #[puya_sdk::method]
    pub fn num_box_round_trip(&self, value: u64) {
        assert(self.num_box.create(8));
        self.num_box.set(value);
        assert(self.num_box.value() == value);
        assert(self.num_box.get() == value);
        assert(self.num_box.length() == 8);
        assert(self.num_box.maybe().0 == value);
        let _ = self.num_box.delete();
        assert(!self.num_box.exists());
        assert(self.num_box.get_or(7) == 7);
    }

    #[puya_sdk::method]
    pub fn item_box_fields(&self) {
        assert(self.item_box.create(Item::ENCODED_SIZE));
        self.item_box.set(Item {
            count: 1,
            flag: false,
        });
        assert(
            self.item_box.value() == Item {
                count: 1,
                flag: false,
            },
        );
        self.item_box.field_count().set(9);
        self.item_box.field_flag().set(true);
        let item = self.item_box.get();
        assert(item.count == 9 && item.flag);
    }

    #[puya_sdk::method]
    pub fn array_box_view(&self, value: u64) {
        self.arr_box.set(Array::new());
        self.arr_box.as_view().append(value);
        assert(self.arr_box.value().len() == 1);
        assert(self.arr_box.get().get(0) == value);
    }

    #[puya_sdk::method]
    pub fn map_modify(&self, key: u64, delta: u64) {
        self.item_map.set(
            key,
            Item {
                count: 1,
                flag: false,
            },
        );
        self.item_map.modify(key, move |mut item| {
            item.count += delta;
            item
        });
        assert(self.item_map.get(key).count == 1 + delta);
        self.item_map.box_at(key).field_count().set(40);
        assert(self.item_map.get(key).count == 40);
        self.item_map.update(key, |mut item| {
            item.flag = true;
            item
        });
        let item = self.item_map.get(key);
        assert(item.count == 40 && item.flag);
    }

    #[puya_sdk::method]
    pub fn map_dynamic_modify(&self, key: u64, suffix: Bytes) {
        self.bytes_map.set(key, Bytes::from_slice(b"base"));
        self.bytes_map.modify(key, move |val| val.concat(suffix));
        assert(self.bytes_map.get(key) == Bytes::from_slice(b"base").concat(suffix));
        self.bytes_map
            .update(key, |_val| Bytes::from_slice(b"replaced"));
        assert(self.bytes_map.get(key) == Bytes::from_slice(b"replaced"));
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
