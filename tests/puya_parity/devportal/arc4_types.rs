#![no_std]

use avm_sdk::arc4::{
    self, Address, Bool, Byte, DynamicBytes, UInt8, UInt16, UInt32, UInt64, UInt128, UInt256,
    UInt512,
};
use avm_sdk::{
    Bytes, DynamicArray, GlobalState, StaticArray, String, arc4_struct, contract, method,
};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Todo {
    pub task: arc4::String,
    pub completed: Bool,
}

type ContactInfo = (arc4::String, arc4::String, UInt64);

#[contract]
pub struct DevPortalArc4Types {
    pub todos: GlobalState<DynamicArray<Todo>>,
    pub contact: GlobalState<ContactInfo>,
}

#[contract]
impl DevPortalArc4Types {
    #[method]
    pub fn add_arc4_uint64(&self, a: UInt64, b: UInt64) -> UInt64 {
        UInt64::from_u64(a.as_u64() + b.as_u64())
    }

    #[method]
    pub fn add_arc4_uint_n(&self, a: UInt8, b: UInt16, c: UInt32, d: UInt64) -> UInt64 {
        avm_sdk::assert(a.len() == 1 && b.len() == 2 && c.len() == 4 && d.len() == 8);
        UInt64::from_u64(a.as_u64() + b.as_u64() + c.as_u64() + d.as_u64())
    }

    #[method]
    pub fn add_arc4_biguint_n(&self, a: UInt128, b: UInt256, c: UInt512) -> UInt512 {
        avm_sdk::assert(a.len() == 16 && b.len() == 32 && c.len() == 64);
        UInt512::from_biguint(a.as_biguint() + b.as_biguint() + c.as_biguint())
    }

    #[method]
    pub fn arc4_byte(&self, a: Byte) -> Byte {
        Byte::from_u64(a.as_u64() + 1)
    }

    #[method]
    pub fn arc4_address_balance(&self, address: Address) -> u64 {
        avm_sdk::assert(address.as_bytes().len() == 32);
        address.balance()
    }

    #[method]
    pub fn arc4_address_roundtrip(&self, address: Address) -> Address {
        let rt = Address::from_bytes(address.as_bytes());
        avm_sdk::assert(rt == address);
        rt
    }

    #[method]
    pub fn arc4_static_array(&self) {
        let arr = StaticArray::<UInt32, 4>::from((
            UInt32::from_u64(1),
            UInt32::from_u64(10),
            UInt32::from_u64(255),
            UInt32::from_u64(1921),
        ));
        let mut total = 0u64;
        for item in arr {
            total += item.as_u64();
        }
        avm_sdk::assert(total == 2187);

        let mut single = StaticArray::<UInt8, 1>::from((UInt8::from_u64(101),));
        single.set(0, UInt8::from_u64(202));
        avm_sdk::assert(single.get(0).as_u64() == 202);
    }

    #[method]
    pub fn hello(&self, name: arc4::String) -> String {
        let mut arr = DynamicArray::from((arc4::String::from_str("Hello"), name));
        arr.extend(DynamicArray::from((arc4::String::from_str("!"),)));
        let _copy = arr.copy();
        let last = arr.pop();
        avm_sdk::assert(last == arc4::String::from_str("!"));
        arr.append(arc4::String::from_str("!"));
        avm_sdk::assert(arr.len() == 3);
        let mut greeting = String::empty();
        for x in arr {
            greeting = greeting + x.native();
        }
        greeting
    }

    #[method]
    pub fn arc4_dynamic_bytes(&self) -> DynamicBytes {
        let mut db = DynamicBytes::from_slice(&[0xff, 0xff, 0xff]);
        avm_sdk::assert(db.native().len() == 3);
        db.set(0, UInt8::from_u64(0));
        db.extend(DynamicBytes::from_slice(&[1, 2]));
        let _ = db.pop();
        db.append(Byte::from_u64(3));
        db
    }

    #[method(abi = "add_todo(string)(string,bool)[]")]
    pub fn add_todo(&self, task: arc4::String) -> DynamicArray<Todo> {
        let mut list = self.todos.get_or(DynamicArray::new());
        list.append(Todo {
            task,
            completed: Bool::new(false),
        });
        self.todos.set(list);
        list
    }

    #[method]
    pub fn complete_todo(&self, task: arc4::String) {
        let mut list = self.todos.get();
        let len = list.len();
        let mut i = 0u64;
        while i < len {
            let mut item = list.get(i);
            if item.task == task {
                item.completed = Bool::new(true);
                list.set(i, item);
                self.todos.set(list);
                return;
            }
            i += 1;
        }
        avm_sdk::abort();
    }

    #[method(abi = "add_contact_info((string,string,uint64))uint64")]
    pub fn add_contact_info(&self, contact: ContactInfo) -> u64 {
        avm_sdk::assert(contact.0 == arc4::String::from_str("Alice"));
        avm_sdk::assert(contact.1 == arc4::String::from_str("alice@something.com"));
        avm_sdk::assert(contact.2.as_u64() == 555_555_555);
        self.contact.set(contact);
        contact.2.as_u64()
    }

    #[method(abi = "return_contact()(string,string,uint64)")]
    pub fn return_contact(&self) -> ContactInfo {
        self.contact.get()
    }

    #[method]
    pub fn encode_decode(&self, value: u64) -> u64 {
        let enc = arc4::encode(value);
        avm_sdk::assert(enc.len() == 8);
        let dec = arc4::decode::<u64>(enc);
        avm_sdk::assert(dec == value);
        dec
    }

    #[method]
    pub fn decode_unvalidated(&self, raw: Bytes) -> UInt64 {
        arc4::decode_unchecked::<UInt64>(raw)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
