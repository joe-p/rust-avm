#![no_std]

use puya_sdk::{DynamicArray, arc4};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(never)]
fn hmm() -> bool {
    false
}

#[inline(never)]
fn hmm_uint64() -> u64 {
    0
}

#[puya_sdk::contract]
pub struct BranchElimination;

#[puya_sdk::contract]
impl BranchElimination {
    #[puya_sdk::method]
    pub fn umm(&self) -> u64 {
        let mut ahuh = 0u64;
        loop {
            let n = hmm_uint64();
            let mut i = 0u64;
            while i < n {
                if hmm() {
                    if hmm() {
                        if hmm() {
                            ahuh += if hmm() { 1 } else { 0 };
                        }
                    }
                }
                i += 1;
            }
            if hmm() {
                break;
            }
        }
        ahuh
    }

    #[puya_sdk::method]
    pub fn umm2(&self) {
        let mut ahuh = 0u64;
        loop {
            if hmm() {
                if hmm() {
                    if hmm() {
                        ahuh += if hmm() { 1 } else { 0 };
                    }
                }
            }
            if hmm() {
                break;
            }
        }
        let _ = ahuh;
    }

    #[puya_sdk::method]
    pub fn calculate(
        &self,
        nested_list: DynamicArray<DynamicArray<arc4::UInt64>>,
        threshold: arc4::UInt64,
    ) {
        let mut total = 0u64;
        let mut num_boosts = 0u64;

        let outer_len = nested_list.len();
        let mut i = 0u64;
        while i < outer_len {
            let inner_list = nested_list.get(i);
            let inner_len = inner_list.len();
            let last_inner_list_index = inner_len - 1;
            let mut j = 0u64;
            while j < inner_len {
                let value = inner_list.get(j);
                if value.as_u64() >= threshold.as_u64() {
                    let has_next = j < last_inner_list_index;
                    if has_next {
                        total += 1;
                        let next_value = inner_list.get(j + 1);
                        if value.as_u64() < next_value.as_u64() {
                            total *= 2;
                            num_boosts += 1;
                        }
                    }
                }
                j += 1;
            }
            i += 1;
        }
        let _ = (total, num_boosts);
    }
}
