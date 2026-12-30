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
        AbiCall::new(app, selector!("dont_call(uint64[])uint64"))
            .args((arr,))
            .submit();

        let mut nested_arr = ImmutableArray::<ImmutableArray<u64>>::new();
        nested_arr = nested_arr.append(arr);
        AbiCall::new(app, selector!("dont_call(uint64[][])uint64"))
            .args((nested_arr,))
            .submit();

        let indirect_nested_arr = ImmutableArray::<MyTuple>::new();
        let _ = indirect_nested_arr.append(MyTuple {
            foo: arr,
            bar: arr.len(),
        });
        AbiCall::new(app, selector!("dont_call((uint64[],uint64)[])uint64"))
            .args((indirect_nested_arr,))
            .submit();
    }
}
