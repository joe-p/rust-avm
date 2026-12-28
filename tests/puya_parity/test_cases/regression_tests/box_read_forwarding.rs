#![no_std]

use avm_sdk::{Array, BoxRef, Bytes, StateBox, arc4, tx};

pub type UInt64Array = Array<arc4::UInt64>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Inner {
    pub x: arc4::UInt64,
    pub arr: UInt64Array,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NativeInner {
    pub x: u64,
    pub arr: Array<u64>,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NativeOuter {
    pub y: u64,
    pub inner: NativeInner,
}

#[avm_sdk::contract]
pub struct BoxReadForwarding {
    #[state(key = "b")]
    b: BoxRef,
    #[state(key = "a")]
    a: StateBox<UInt64Array>,
    #[state(key = "d")]
    d: StateBox<Inner>,
    #[state(key = "t")]
    t: StateBox<Array<u64>>,
    #[state(key = "n")]
    n: StateBox<NativeInner>,
    #[state(key = "o")]
    o: StateBox<NativeOuter>,
}

#[avm_sdk::contract]
impl BoxReadForwarding {
    #[avm_sdk::method]
    pub fn run_all(&self) {
        self.b.put(Bytes::from_slice(b"abcd"));
        self.a.set(UInt64Array::from((
            arc4::UInt64::from_u64(1),
            arc4::UInt64::from_u64(2),
        )));
        self.d.set(Inner {
            x: arc4::UInt64::from_u64(1),
            arr: UInt64Array::from((
                arc4::UInt64::from_u64(1),
                arc4::UInt64::from_u64(2),
            )),
        });
        self.t.set(Array::from((1u64, 2u64)));
        self.n.set(NativeInner {
            x: 1,
            arr: Array::from((1u64, 2u64)),
        });
        self.o.set(NativeOuter {
            y: 1,
            inner: NativeInner {
                x: 1,
                arr: Array::from((1u64, 2u64)),
            },
        });

        self.bytes_len_after_put();
        self.bytes_extract_after_splice();
        self.bytes_len_after_subroutine_write();
        self.bytes_len_after_conditional_put();
        self.bytes_len_in_loop_with_put();
        self.array_len_after_append();
        self.array_element_after_set();
        self.array_append_write_back_after_put();
        self.struct_array_replaced_with_other_array();
        self.array_two_copies_written_back_in_order();
        self.nested_struct_copy_before_set();
        self.nested_struct_copy_before_append();
        self.native_field_copy_iterated_while_modified();
    }

    #[avm_sdk::method]
    pub fn pad(&self) {}

    #[inline(never)]
    fn bytes_len_after_put(&self) {
        let m = self.b.get();
        self.b.put(Bytes::from_slice(&[5u8]));
        avm_sdk::assert(m.len() == 4);
        self.b.put(Bytes::from_slice(b"abcd"));
    }

    #[inline(never)]
    fn bytes_extract_after_splice(&self) {
        let m = self.b.get();
        self.b.splice(0, 1, Bytes::from_slice(b"qqq"));
        avm_sdk::assert(m.extract(0, 2) == Bytes::from_slice(b"ab"));
        self.b.put(Bytes::from_slice(b"abcd"));
    }

    #[inline(never)]
    fn bytes_len_after_subroutine_write(&self) {
        let m = self.b.get();
        self.write_b();
        avm_sdk::assert(m.len() == 4);
        self.b.put(Bytes::from_slice(b"abcd"));
    }

    #[inline(never)]
    fn write_b(&self) {
        self.b.put(Bytes::from_slice(b"x"));
    }

    #[inline(never)]
    fn bytes_len_after_conditional_put(&self) {
        let m = self.b.get();
        if tx::num_app_args() != 0 {
            self.b.put(Bytes::from_slice(b"x"));
        }
        avm_sdk::assert(m.len() == 4);
        self.b.put(Bytes::from_slice(b"abcd"));
    }

    #[inline(never)]
    fn bytes_len_in_loop_with_put(&self) {
        let m = self.b.get();
        let mut total = 0u64;
        let mut i = 0u64;
        while i < 2 {
            total += m.len();
            self.b.put(Bytes::from_slice(b"x"));
            i += 1;
        }
        avm_sdk::assert(total == 8);
    }

    #[inline(never)]
    fn array_len_after_append(&self) {
        let m = self.a.get();
        self.a.as_view().append(arc4::UInt64::from_u64(9));
        avm_sdk::assert(m.len() == 2);
        self.a.set(UInt64Array::from((
            arc4::UInt64::from_u64(1),
            arc4::UInt64::from_u64(2),
        )));
    }

    #[inline(never)]
    fn array_element_after_set(&self) {
        let m = self.a.get();
        self.a.as_view().set_item(0, arc4::UInt64::from_u64(7));
        avm_sdk::assert(m.get(0).as_u64() == 1);
        self.a.set(UInt64Array::from((
            arc4::UInt64::from_u64(1),
            arc4::UInt64::from_u64(2),
        )));
    }

    #[inline(never)]
    fn array_append_write_back_after_put(&self) {
        let mut m = self.a.get();
        self.a.set(UInt64Array::from((arc4::UInt64::from_u64(7),)));
        m.push(arc4::UInt64::from_u64(9));
        self.a.set(m);
        avm_sdk::assert(
            self.a.get()
                == UInt64Array::from((
                    arc4::UInt64::from_u64(1),
                    arc4::UInt64::from_u64(2),
                    arc4::UInt64::from_u64(9),
                )),
        );
    }

    #[inline(never)]
    fn struct_array_replaced_with_other_array(&self) {
        let mut m = self.d.get();
        let mut other = UInt64Array::from((arc4::UInt64::from_u64(5),));
        other.push(arc4::UInt64::from_u64(9));
        m.arr = other;
        self.d.set(m);
        avm_sdk::assert(
            self.d.field_arr().read_all()
                == UInt64Array::from((
                    arc4::UInt64::from_u64(5),
                    arc4::UInt64::from_u64(9),
                )),
        );
    }

    #[inline(never)]
    fn array_two_copies_written_back_in_order(&self) {
        let mut m0 = self.t.get();
        m0.set(0, 123);
        let mut m1 = self.t.get();
        m1.set(1, 321);
        self.t.set(m0);
        self.t.set(m1);
        avm_sdk::assert(self.t.get() == Array::from((1u64, 321u64)));
    }

    #[inline(never)]
    fn nested_struct_copy_before_set(&self) {
        let m = self.o.get().inner;
        self.o.field_inner().field_arr().set_item(0, 7);
        avm_sdk::assert(m.arr.get(0) == 1);
        avm_sdk::assert(self.o.field_inner().field_arr().get_item(0) == 7);
        self.o.field_inner().field_arr().set_item(0, 1);
    }

    #[inline(never)]
    fn nested_struct_copy_before_append(&self) {
        let m = self.o.get().inner;
        self.o.field_inner().field_arr().append(9);
        avm_sdk::assert(m.arr.len() == 2);
        avm_sdk::assert(self.o.field_inner().field_arr().len() == 3);
        avm_sdk::assert(self.o.field_inner().field_arr().pop() == 9);
    }

    #[inline(never)]
    fn native_field_copy_iterated_while_modified(&self) {
        let mut total = 0u64;
        let copy = self.n.get().arr;
        let n = copy.len();
        let mut i = 0u64;
        while i < n {
            self.n.field_arr().set_item(1, 100);
            total += copy.get(i);
            i += 1;
        }
        avm_sdk::assert(total == 3);
        self.n.field_arr().set_item(1, 2);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
