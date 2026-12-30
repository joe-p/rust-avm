#![no_std]

use puya_sdk::{FixedArray, ImmutableArray, ReferenceArray, assert, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct ImmutableArrayInitContract;

#[contract]
impl ImmutableArrayInitContract {
    #[method]
    pub fn test_immutable_array_init(&self) {
        let a1 = ImmutableArray::<u64>::from((1u64, 2u64, 3u64));
        let a2 = ImmutableArray::<u64>::from_fixed(FixedArray::from((1u64, 2u64, 3u64)));
        assert(a1.len() == a2.len());
        assert(a1.get(0) == a2.get(0));
        assert(a1.get(1) == a2.get(1));
        assert(a1.get(2) == a2.get(2));

        let a3 = ImmutableArray::<u64>::from_ref(ReferenceArray::from((1u64, 2u64, 3u64)));
        assert(a3.len() == 3);
        assert(a1.get(0) == a3.get(0));
        assert(a1.get(1) == a3.get(1));
        assert(a1.get(2) == a3.get(2));

        let a4 = ImmutableArray::<u64>::from((1u64, 2u64, 3u64));
        assert(a1.len() == a4.len());
        assert(a1.get(0) == a4.get(0));
        assert(a1.get(1) == a4.get(1));
        assert(a1.get(2) == a4.get(2));
    }

    #[method]
    pub fn test_immutable_array_init_without_type_generic(&self) {
        let a1 = ImmutableArray::from((1u64, 2u64, 3u64));
        let a2 = ImmutableArray::from_fixed(FixedArray::from((1u64, 2u64, 3u64)));
        assert(a1.len() == a2.len());
        assert(a1.get(0) == a2.get(0));
        assert(a1.get(1) == a2.get(1));
        assert(a1.get(2) == a2.get(2));

        let a3 = ImmutableArray::from_ref(ReferenceArray::from((1u64, 2u64, 3u64)));
        assert(a3.len() == 3);
        assert(a1.get(0) == a3.get(0));
        assert(a1.get(1) == a3.get(1));
        assert(a1.get(2) == a3.get(2));

        let a4 = ImmutableArray::from((1u64, 2u64, 3u64));
        assert(a1.len() == a4.len());
        assert(a1.get(0) == a4.get(0));
        assert(a1.get(1) == a4.get(1));
        assert(a1.get(2) == a4.get(2));
    }

    #[method]
    pub fn test_reference_array_init(&self) {
        let a1 = ReferenceArray::<u64>::from((1u64, 2u64, 3u64));
        let a2 = ReferenceArray::<u64>::from_fixed(FixedArray::from((1u64, 2u64, 3u64)));
        assert(a1.len() == a2.len());
        assert(a1.get(0) == a2.get(0));
        assert(a1.get(1) == a2.get(1));
        assert(a1.get(2) == a2.get(2));

        let a3 = ReferenceArray::<u64>::from_immutable(ImmutableArray::from((1u64, 2u64, 3u64)));
        assert(a3.len() == 3);
        assert(a1.get(0) == a3.get(0));
        assert(a1.get(1) == a3.get(1));
        assert(a1.get(2) == a3.get(2));

        let a4 = ReferenceArray::<u64>::from((1u64, 2u64, 3u64));
        assert(a1.len() == a4.len());
        assert(a1.get(0) == a4.get(0));
        assert(a1.get(1) == a4.get(1));
        assert(a1.get(2) == a4.get(2));
    }

    #[method]
    pub fn test_reference_array_init_without_type_generic(&self) {
        let a1 = ReferenceArray::from((1u64, 2u64, 3u64));
        let a2 = ReferenceArray::from_fixed(FixedArray::from((1u64, 2u64, 3u64)));
        assert(a1.len() == a2.len());
        assert(a1.get(0) == a2.get(0));
        assert(a1.get(1) == a2.get(1));
        assert(a1.get(2) == a2.get(2));

        let a3 = ReferenceArray::from_immutable(ImmutableArray::from((1u64, 2u64, 3u64)));
        assert(a3.len() == 3);
        assert(a1.get(0) == a3.get(0));
        assert(a1.get(1) == a3.get(1));
        assert(a1.get(2) == a3.get(2));

        let a4 = ReferenceArray::from((1u64, 2u64, 3u64));
        assert(a1.len() == a4.len());
        assert(a1.get(0) == a4.get(0));
        assert(a1.get(1) == a4.get(1));
        assert(a1.get(2) == a4.get(2));
    }
}
