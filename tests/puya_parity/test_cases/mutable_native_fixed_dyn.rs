#![no_std]

use avm_sdk::{FixedArray, GlobalState, String, arc4_struct, bare, contract, global, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Data {
    pub timestamp: u64,
    pub value: String,
}

#[contract]
pub struct FixedArrayDynamicElements {
    pub data: GlobalState<FixedArray<Data, 3>>,
}

#[contract]
impl FixedArrayDynamicElements {
    #[bare(create)]
    pub fn on_create(&mut self) {
        let default = Data {
            timestamp: global::latest_timestamp(),
            value: String::empty(),
        };
        self.data.set(FixedArray::<Data, 3>::full(default));
    }

    #[method]
    pub fn write_at_index(&mut self, index: u64, value: String) {
        let mut arr = self.data.get();
        arr.set(
            index,
            Data {
                timestamp: global::latest_timestamp(),
                value,
            },
        );
        self.data.set(arr);
    }

    #[method(abi = "read_at_index(uint64)(uint64,string)")]
    pub fn read_at_index(&self, index: u64) -> Data {
        self.data.get().get(index)
    }
}
