#![no_std]

use avm_sdk::{GlobalState, approval, assert, clear};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn func_a(flag: GlobalState<bool>, res: bool) -> bool {
    flag.set(true);
    res
}

#[inline(never)]
fn func_b(flag: GlobalState<bool>, res: bool) -> bool {
    flag.set(true);
    res
}

#[inline(never)]
fn assert_and_reset(
    flag_a: GlobalState<bool>,
    flag_b: GlobalState<bool>,
    expected_a: bool,
    expected_b: bool,
) {
    assert(flag_a.get() == expected_a);
    assert(flag_b.get() == expected_b);
    flag_a.set(false);
    flag_b.set(false);
}

#[approval]
pub fn approval() -> bool {
    let did_a = GlobalState::<bool>::new(b"did_execute_a");
    let did_b = GlobalState::<bool>::new(b"did_execute_b");
    did_a.set(false);
    did_b.set(false);

    // Short-circuit OR: true || b -> b skipped
    assert(func_a(did_a, true) || func_b(did_b, true));
    assert_and_reset(did_a, did_b, true, false);

    // Short-circuit OR: false || b -> both execute
    assert(func_a(did_a, false) || func_b(did_b, true));
    assert_and_reset(did_a, did_b, true, true);

    // Short-circuit AND: false && b -> b skipped
    assert(!(func_a(did_a, false) && func_b(did_b, true)));
    assert_and_reset(did_a, did_b, true, false);

    // Ternary: only chosen branch executes
    let v = if true { func_a(did_a, true) } else { func_b(did_b, true) };
    assert(v);
    assert_and_reset(did_a, did_b, true, false);

    // Tuple element evaluation: both elements evaluate before indexing
    let tup = (func_a(did_a, true), func_b(did_b, true));
    assert(tup.0);
    assert_and_reset(did_a, did_b, true, true);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
