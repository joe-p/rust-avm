#![no_std]

use puya_sdk::arc4::AbiCall;
use puya_sdk::{AppId, ImmutableArray, arc4_struct, contract, method, selector};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyTuple {
    pub foo: ImmutableArray<u64>,
    pub bar: u64,
}

#[contract]
pub struct AbiCallContract;

#[contract]
impl AbiCallContract {
    #[method]
    pub fn test_implicit_conversion_abi_call(&self, arr: ImmutableArray<u64>, app: AppId) {
        AbiCall::new(app, puya_sdk::arc4::method_selector(<TestCasesArrayUnusedOptAllowedAbiMarker as TestCasesArrayUnusedOptAllowedAbi>::dont_call))
            .args((arr,))
            .submit();

        let mut nested_arr = ImmutableArray::<ImmutableArray<u64>>::new();
        nested_arr = nested_arr.append(arr);
        AbiCall::new(app, puya_sdk::arc4::method_selector(<TestCasesArrayUnusedOptAllowedAbiMarker as TestCasesArrayUnusedOptAllowedAbi>::dont_call_2))
            .args((nested_arr,))
            .submit();

        let indirect_nested_arr = ImmutableArray::<MyTuple>::new();
        let _ = indirect_nested_arr.append(MyTuple {
            foo: arr,
            bar: arr.len(),
        });
        AbiCall::new(app, puya_sdk::arc4::method_selector(<TestCasesArrayUnusedOptAllowedAbiMarker as TestCasesArrayUnusedOptAllowedAbi>::dont_call_3))
            .args((indirect_nested_arr,))
            .submit();
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait TestCasesArrayUnusedOptAllowedAbi {
    #[puya_sdk::method(name = "dont_call")]
    fn dont_call(&self, arg0: puya_sdk::DynamicArray<u64>) -> u64;
    #[puya_sdk::method(name = "dont_call")]
    fn dont_call_2(&self, arg0: puya_sdk::DynamicArray<puya_sdk::DynamicArray<u64>>) -> u64;
    #[puya_sdk::method(name = "dont_call")]
    fn dont_call_3(&self, arg0: puya_sdk::DynamicArray<(puya_sdk::DynamicArray<u64>, u64)>) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct TestCasesArrayUnusedOptAllowedAbiMarker;
impl TestCasesArrayUnusedOptAllowedAbi for TestCasesArrayUnusedOptAllowedAbiMarker {}

