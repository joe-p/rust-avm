#![no_std]

use avm_sdk::{AppId, ImmutableArray, arc4, arc4_struct, contract, method, selector};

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
        arc4::abi_call_1(app, selector!("dont_call(uint64[])uint64"), arr);

        let mut nested_arr = ImmutableArray::<ImmutableArray<u64>>::new();
        nested_arr = nested_arr.append(arr);
        arc4::abi_call_1(app, selector!("dont_call(uint64[][])uint64"), nested_arr);

        let indirect_nested_arr = ImmutableArray::<MyTuple>::new();
        let _ = indirect_nested_arr.append(MyTuple {
            foo: arr,
            bar: arr.len(),
        });
        arc4::abi_call_1(
            app,
            selector!("dont_call((uint64[],uint64)[])uint64"),
            indirect_nested_arr,
        );
    }
}
