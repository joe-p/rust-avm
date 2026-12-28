#![no_std]

use avm_sdk::{Array, ReferenceArray, StateBox, arc4};

pub type BoolArray = Array<arc4::Bool>;

#[avm_sdk::contract]
pub struct BoxBoolArrayAppendRead {
    boxed: StateBox<BoolArray>,
}

#[avm_sdk::contract]
impl BoxBoolArrayAppendRead {
    #[avm_sdk::method]
    pub fn box_round_trip(&self) {
        avm_sdk::ensure_budget(40_000);
        let n = 17u64;
        self.boxed.set(BoolArray::new());
        let view = self.boxed.as_view();

        let mut i = 0u64;
        while i < n {
            view.append(arc4::Bool::new(i % 3 != 2));
            i += 1;
        }
        avm_sdk::assert(view.len() == n);
        avm_sdk::assert(self.boxed.length_checked() == 2 + (n + 7) / 8);
        let mut i = 0u64;
        while i < n {
            avm_sdk::assert(view.get_item(i).native() == (i % 3 != 2));
            i += 1;
        }

        let mut i = 0u64;
        while i < n {
            view.set_item(i, arc4::Bool::new(i % 2 == 0));
            i += 1;
        }
        let mut i = 0u64;
        while i < n {
            avm_sdk::assert(view.get_item(i).native() == (i % 2 == 0));
            i += 1;
        }

        let ext = BoolArray::from((
            arc4::Bool::new(true),
            arc4::Bool::new(false),
            arc4::Bool::new(true),
        ));
        view.extend(ext);
        avm_sdk::assert(view.len() == n + 3);
        avm_sdk::assert(
            view.get_item(n).native()
                && !view.get_item(n + 1).native()
                && view.get_item(n + 2).native(),
        );

        let ref_ext = ReferenceArray::<arc4::Bool>::from((
            arc4::Bool::new(false),
            arc4::Bool::new(true),
        ));
        view.extend_ref_bools(ref_ext);
        avm_sdk::assert(view.len() == n + 5);
        avm_sdk::assert(!view.get_item(n + 3).native() && view.get_item(n + 4).native());
    }

    #[avm_sdk::method]
    pub fn box_out_of_bounds(&self) -> bool {
        self.boxed.set(BoolArray::from((
            arc4::Bool::new(true),
            arc4::Bool::new(true),
        )));
        self.boxed.as_view().get_item(2).native()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
