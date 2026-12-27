#![no_std]

use avm_sdk::{Array, FixedArray, ImmutableArray, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct NativeArraysAlgo;

#[contract]
impl NativeArraysAlgo {
    #[method(name = "buildArray")]
    pub fn build_array(&self) -> Array<u64> {
        let mut arr = Array::<u64>::new();
        arr.push(1);
        arr.push(2);
        arr.push(3);
        arr.push(4);
        arr
    }

    #[method(name = "doThings")]
    pub fn do_things(&self) {
        let mut arr = self.build_array();
        arr.set(1, 10);
        let snap = arr.copy();
        arr.extend(snap);
        arr.push(11);
        arr.push(12);
        arr.push(13);

        let f_arr1 = FixedArray::<u64, 4>::zeroed();
        let mut r_arr1 = ImmutableArray::from((1u64, 2u64, 3u64, 4u64, 5u64));
        let arr3 = r_arr1 + ImmutableArray::from_fixed(f_arr1);
        avm_sdk::assert(arr3.len() == 9);
        avm_sdk::assert(arr3.get(0) == 1 && arr3.get(4) == 5 && arr3.get(5) == 0);

        let arr4 = ImmutableArray::from_fixed(f_arr1) + r_arr1;
        avm_sdk::assert(arr4.len() == 9);
        avm_sdk::assert(arr4.get(0) == 0 && arr4.get(4) == 1 && arr4.get(8) == 5);

        let arr8 = ImmutableArray::from_fixed(f_arr1) + arr.freeze();
        avm_sdk::assert(arr8.len() == 15);
        avm_sdk::assert(arr8.get(4) == 1 && arr8.get(5) == 10 && arr8.get(14) == 13);

        let arr5 = r_arr1 + arr.freeze();
        avm_sdk::assert(arr5.len() == 16);
        avm_sdk::assert(arr5.get(0) == 1 && arr5.get(6) == 10 && arr5.get(15) == 13);

        r_arr1 = r_arr1.pop();
        avm_sdk::assert(r_arr1.len() == 4);
    }
}
