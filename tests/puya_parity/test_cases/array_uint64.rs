#![no_std]

use avm_sdk::{Array, ReferenceArray, contract, method, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct Contract;

#[contract]
impl Contract {
    #[method]
    pub fn test_array(&self) {
        let mut arr = ReferenceArray::<u64>::new();
        avm_sdk::assert(arr.is_empty());

        arr.push(42);
        avm_sdk::assert(arr.len() == 1);
        avm_sdk::assert(arr.get_last() == 42);

        add_x(&mut arr, 5);
        avm_sdk::assert(arr.len() == 6);
        avm_sdk::assert(arr.get_last() == 4);

        pop_x(&mut arr, 3, 4);
        avm_sdk::assert(arr.len() == 3);
        avm_sdk::assert(arr.get_last() == 1);

        arr.push(43);
        avm_sdk::assert(arr.len() == 4);
        avm_sdk::assert(arr.get_last() == 43);
        avm_sdk::assert(arr.get(0) == 42);

        add_x(&mut arr, 10);
        avm_sdk::assert(arr.len() == 14);
        avm_sdk::assert(arr.get_last() == 9);

        arr.push(44);
        avm_sdk::assert(arr.len() == 15);
        avm_sdk::assert(arr.get_last() == 44);

        return_ref_self(&mut arr);
        let first = arr.get(0);
        arr.set(0, first + 2);
        avm_sdk::assert(arr.len() == 17);
        avm_sdk::assert(arr.get(0) == 44);
        avm_sdk::assert(arr.get(15) == 99);
        avm_sdk::assert(arr.get(16) == 100);
    }

    #[method]
    pub fn test_array_extend(&self) {
        let mut arr = ReferenceArray::<u64>::new();
        add_x(&mut arr, 1);
        let mut arr2 = ReferenceArray::<u64>::new();
        arr2.push(1);
        arr2.push(2);
        arr2.push(3);
        arr.extend(arr2);
        avm_sdk::assert(arr.len() == 4);
    }

    #[method]
    pub fn test_array_multiple_append(&self) {
        let mut arr = ReferenceArray::<u64>::new();
        add_x(&mut arr, 1);
        arr.push(1);
        arr.push(2);
        arr.push(3);
        avm_sdk::assert(arr.len() == 4);
    }

    #[method]
    pub fn overhead(&self) {}

    #[method]
    pub fn test_array_too_long(&self) {
        let mut array = ReferenceArray::<u64>::new();
        let mut i = 0u64;
        while i < 512 {
            array.push(i);
            i += 1;
        }
        avm_sdk::assert(array.len() == 512);
        array.push(512); // exceeds 4096 B AVM stack bytes limit
    }

    #[method]
    pub fn test_array_copy_and_extend(&self) {
        let mut array = ReferenceArray::<u64>::new();
        let mut i = 0u64;
        while i < 5 {
            array.push(i);
            i += 1;
        }
        let array2 = array.copy();

        array.push(5);
        avm_sdk::assert(array.len() == 6);
        avm_sdk::assert(array.get_last() == 5);

        avm_sdk::assert(array2.len() == 5);
        avm_sdk::assert(array2.get_last() == 4);

        array.extend(array2);
        avm_sdk::assert(array.len() == 11);
        avm_sdk::assert(array2.len() == 5);
        avm_sdk::assert(array.get_last() == 4);
        avm_sdk::assert(array.get(4) == 4);
        avm_sdk::assert(array.get(5) == 5);
        avm_sdk::assert(array.get(6) == 0);
    }

    #[method]
    pub fn test_array_evaluation_order(&self) {
        let mut arr = ReferenceArray::<u64>::new();
        arr.push(3);
        append_length(&mut arr);
        append_length(&mut arr);
        let snap = arr.copy();
        arr.extend(snap);
        avm_sdk::assert(arr.len() == 6);
        avm_sdk::assert(arr.get(0) == 3);
        avm_sdk::assert(arr.get(1) == 1);
        avm_sdk::assert(arr.get(2) == 2);
        avm_sdk::assert(arr.get(3) == 3);
        avm_sdk::assert(arr.get(4) == 1);
        avm_sdk::assert(arr.get(5) == 2);

        append_length(&mut arr);
        let rhs_val = arr.get_last();
        append_length(&mut arr);
        let idx = arr.get(0);
        arr.set(idx, rhs_val);
        avm_sdk::assert(arr.len() == 8);
        avm_sdk::assert(arr.get(6) == 6);
        avm_sdk::assert(arr.get(7) == 7);
        avm_sdk::assert(arr.get(3) == 6);
    }

    #[method]
    pub fn test_array_assignment_maximum_cursage(&self) {
        let mut arr = ReferenceArray::<u64>::new();
        arr.push(3);
        append_length(&mut arr);
        arr.set(0, 42);
        avm_sdk::assert(arr.len() == 2);
        avm_sdk::assert(arr.get(0) == 42);
        avm_sdk::assert(arr.get(1) == 1);
    }

    #[method]
    pub fn test_allocations(&self, num: u64) {
        let mut i = 0u64;
        while i < num {
            let mut alloc_test = ReferenceArray::<u64>::new();
            add_x(&mut alloc_test, 1);
            i += 1;
        }
    }

    #[method]
    pub fn test_iteration(&self) {
        let mut arr = ReferenceArray::<u64>::new();
        let mut val = 0u64;
        while val < 5 {
            arr.push(val);
            val += 1;
        }
        avm_sdk::assert(arr.len() == 5);

        let mut last = 0u64;
        for value in arr {
            avm_sdk::assert(value >= last);
            last = value;
        }

        let mut idx = 0u64;
        for value in arr {
            avm_sdk::assert(value == idx);
            idx += 1;
        }

        for value in arr.rev() {
            avm_sdk::assert(value <= last);
            last = value;
        }

        let mut arc4_arr = Array::<u64>::new();
        let mut native_arr = ReferenceArray::<u64>::new();
        let mut i = 0u64;
        while i < 5 {
            arc4_arr.push(i);
            native_arr.push(i);
            i += 1;
        }
        let mut combined_arr = arc4_arr;
        combined_arr.extend_from_ref(native_arr);
        avm_sdk::assert(combined_arr.len() == 10);
        avm_sdk::assert(combined_arr.get(0) == 0);
        avm_sdk::assert(combined_arr.get(4) == 4);
        avm_sdk::assert(combined_arr.get(5) == 0);
        avm_sdk::assert(combined_arr.get(9) == 4);
    }

    #[method]
    pub fn test_quicksort(&self) {
        let mut rnd = ReferenceArray::<u64>::new();
        let sender = tx::sender().as_bytes();
        let mut i = 0u64;
        while i < 32 {
            rnd.push(sender.get_byte(i) as u64);
            i += 1;
        }
        avm_sdk::assert(rnd.len() == 32);

        let last_idx = rnd.len() - 1;
        quicksort_window(&mut rnd, 0, last_idx);

        let mut last = 0u64;
        for value in rnd {
            avm_sdk::assert(value >= last);
            last = value;
        }
    }

    #[method]
    pub fn test_unobserved_write(&self) {
        let mut arr = create_array();
        let last = arr.len() - 1;
        arr.set(last, 0);
        assert_last_is_zero(arr);
        arr.set(last, 1);
        avm_sdk::assert(arr.get(last) == 1);
    }
}

fn quicksort_window(arr: &mut ReferenceArray<u64>, window_left: u64, window_right: u64) {
    let mut left = window_left;
    let mut right = window_right;
    let pivot = arr.get((window_left + window_right) / 2);

    loop {
        while arr.get(left) < pivot {
            left += 1;
        }
        let mut went_neg = false;
        while pivot < arr.get(right) {
            if right == 0 {
                went_neg = true;
                break;
            }
            right -= 1;
        }
        if !went_neg {
            if left < right {
                let lv = arr.get(left);
                let rv = arr.get(right);
                arr.set(left, rv);
                arr.set(right, lv);
                left += 1;
                if right == 0 {
                    break;
                }
                right -= 1;
                if left <= right {
                    continue;
                }
                break;
            }
            if left == right {
                left += 1;
                if right != 0 {
                    right -= 1;
                }
                break;
            }
        }
        break;
    }

    if window_left < right {
        quicksort_window(arr, window_left, right);
    }
    if left < window_right {
        quicksort_window(arr, left, window_right);
    }
}

#[inline(never)]
fn create_array() -> ReferenceArray<u64> {
    let mut arr = ReferenceArray::<u64>::new();
    let mut i = 0u64;
    while i < 5 {
        arr.push(i);
        i += 1;
    }
    arr
}

#[inline(never)]
fn assert_last_is_zero(arr: ReferenceArray<u64>) {
    avm_sdk::assert(arr.get(arr.len() - 1) == 0);
}

fn return_ref_self(arr: &mut ReferenceArray<u64>) {
    arr.push(99);
    arr.push(100);
}

fn add_x(arr: &mut ReferenceArray<u64>, x: u64) {
    let mut i = 0u64;
    while i < x {
        arr.push(i);
        i += 1;
    }
}

fn pop_x(arr: &mut ReferenceArray<u64>, x: u64, mut expected: u64) {
    let mut i = 0u64;
    while i < x {
        let popped = arr.pop();
        avm_sdk::assert(popped == expected);
        expected -= 1;
        i += 1;
    }
}

fn append_length(arr: &mut ReferenceArray<u64>) {
    let len = arr.len();
    arr.push(len);
}
