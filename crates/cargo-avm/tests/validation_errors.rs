//! Compile-fail tests verifying `rustc_codegen_avm`'s MIR validation pass emits
//! clear span diagnostics rejecting unsupported Rust constructs.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn backend_path() -> PathBuf {
    let cargo_avm = env!("CARGO_BIN_EXE_cargo-avm");
    let backend_dir = PathBuf::from(cargo_avm)
        .parent()
        .expect("profile dir")
        .to_path_buf();
    let lib_name = if cfg!(target_os = "macos") {
        "librustc_codegen_avm.dylib"
    } else if cfg!(target_os = "windows") {
        "rustc_codegen_avm.dll"
    } else {
        "librustc_codegen_avm.so"
    };
    backend_dir.join(lib_name)
}

/// Compiles an invalid inline contract fixture and asserts compilation FAILS with a
/// stderr diagnostic containing `expected_err_substr`.
fn assert_compile_fail(name: &str, lib_rs: &str, expected_err_substr: &str) {
    let root = workspace_root();
    let fixture_dir = root.join("target/test-fixtures/compile-fail").join(name);
    let src_dir = fixture_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create fixture src dir");

    let macros_path = root.join("crates/avm-macros");
    let cargo_toml = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
avm-macros = {{ path = "{}" }}

[workspace]
"#,
        macros_path.display()
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write src/lib.rs");

    let shared_target_dir = root.join("target/avm-snapshot-target");
    let cargo_avm = env!("CARGO_BIN_EXE_cargo-avm");
    let backend = backend_path();

    let output = Command::new(cargo_avm)
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--debug", "--manifest-path"])
        .arg(fixture_dir.join("Cargo.toml"))
        .arg("--backend")
        .arg(&backend)
        .output()
        .expect("invoke cargo-avm");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "expected `{name}` to fail MIR validation, but it succeeded!\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains(expected_err_substr),
        "expected stderr for `{name}` to contain `{expected_err_substr}`, got:\n{stderr}"
    );
}

#[test]
fn rejects_floating_point_types() {
    assert_compile_fail(
        "reject_float",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

#[inline(never)]
fn bad(x: f64) -> u64 {
    (x + 1.5) as u64
}

#[avm_macros::approval]
pub fn approval() -> u64 {
    bad(3.0)
}
"#,
        "floating-point",
    );
}

#[test]
fn rejects_raw_pointers() {
    assert_compile_fail(
        "reject_raw_ptr",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

#[inline(never)]
fn bad(x: u64) -> u64 {
    let p: *const u64 = &x;
    p as usize as u64
}

#[avm_macros::approval]
pub fn approval() -> u64 {
    bad(42)
}
"#,
        "raw pointer",
    );
}

#[test]
fn rejects_dynamic_dispatch() {
    assert_compile_fail(
        "reject_dyn_trait",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

trait Eval {
    fn eval(&self) -> u64;
}

impl Eval for u64 {
    fn eval(&self) -> u64 { *self }
}

#[inline(never)]
fn call_dyn(v: &dyn Eval) -> u64 {
    v.eval()
}

#[avm_macros::approval]
pub fn approval() -> u64 {
    let x = 7u64;
    call_dyn(&x)
}
"#,
        "dynamic dispatch",
    );
}

#[test]
fn rejects_function_pointers() {
    assert_compile_fail(
        "reject_fn_ptr",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

fn inc(x: u64) -> u64 { x + 1 }

#[inline(never)]
fn apply(f: fn(u64) -> u64, x: u64) -> u64 {
    f(x)
}

#[avm_macros::approval]
pub fn approval() -> u64 {
    apply(inc, 41)
}
"#,
        "function pointer",
    );
}

#[test]
fn rejects_reference_stored_in_struct() {
    assert_compile_fail(
        "reject_ref_in_struct",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

struct Holder<'a> {
    ptr: &'a u64,
}

#[inline(never)]
fn read_holder(h: Holder<'_>) -> u64 {
    *h.ptr
}

#[avm_macros::approval]
pub fn approval() -> u64 {
    let x = 99u64;
    read_holder(Holder { ptr: &x })
}
"#,
        "stored inside a struct/enum",
    );
}

#[test]
fn rejects_returning_mut_ref() {
    assert_compile_fail(
        "reject_ret_mut_ref",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

#[inline(never)]
fn bad(x: &mut u64) -> &mut u64 {
    x
}

#[avm_macros::approval]
pub fn approval() -> u64 {
    let mut v = 1u64;
    *bad(&mut v) = 2;
    v
}
"#,
        "returning `&mut T`",
    );
}

#[test]
fn rejects_dynamic_mut_ref_target() {
    assert_compile_fail(
        "reject_dyn_mut_ref",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

#[inline(never)]
fn bad(cond: bool, mut a: u64, mut b: u64) -> u64 {
    let r: &mut u64 = if cond { &mut a } else { &mut b };
    *r = 99;
    a + b
}

#[avm_macros::approval]
pub fn approval() -> u64 {
    bad(true, 1, 2)
}
"#,
        "multiple dynamic targets",
    );
}

#[test]
fn rejects_logged_error_with_colon_in_code_or_message() {
    assert_compile_fail(
        "reject_logged_err_colon_code",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

#[avm_macros::approval]
pub fn approval() -> u64 {
    avm_macros::logged_err!("bad:code", "msg");
}
"#,
        "cannot contain ':'",
    );
    assert_compile_fail(
        "reject_logged_err_colon_msg",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

#[avm_macros::approval]
pub fn approval() -> u64 {
    avm_macros::logged_assert!(false, "E01", "bad:message");
    1
}
"#,
        "cannot contain ':'",
    );
}

#[test]
fn rejects_out_of_range_scratch_slots() {
    assert_compile_fail(
        "reject_scratch_slot_oob",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

#[avm_macros::contract(scratch_slots = "256")]
pub struct BadScratch;
"#,
        "exceeds maximum AVM scratch slot 255",
    );
}

#[test]
fn rejects_logged_error_invalid_prefix() {
    assert_compile_fail(
        "reject_logged_err_bad_prefix",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

#[avm_macros::approval]
pub fn approval() -> u64 {
    avm_macros::logged_assert!(false, "01", prefix = "BAD");
    1
}
"#,
        "logged error prefix must be",
    );
}

fn assert_compile_fail_with_sdk(name: &str, lib_rs: &str, expected_err_substr: &str) {
    let root = workspace_root();
    let fixture_dir = root.join("target/test-fixtures/compile-fail").join(name);
    let src_dir = fixture_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create fixture src dir");

    let macros_path = root.join("crates/avm-macros");
    let sdk_path = root.join("crates/avm-sdk");
    let cargo_toml = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
avm-macros = {{ path = "{}" }}
avm-sdk = {{ path = "{}" }}

[workspace]
"#,
        macros_path.display(),
        sdk_path.display()
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write src/lib.rs");

    let shared_target_dir = root.join("target/avm-puya-parity-target");
    let cargo_avm = env!("CARGO_BIN_EXE_cargo-avm");
    let backend = backend_path();

    let output = Command::new(cargo_avm)
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(fixture_dir.join("Cargo.toml"))
        .arg("--backend")
        .arg(&backend)
        .output()
        .expect("invoke cargo-avm");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "expected `{name}` to fail validation, but it succeeded!\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains(expected_err_substr),
        "expected stderr for `{name}` to contain `{expected_err_substr}`, got:\n{stderr}"
    );
}

#[test]
fn rejects_logicsig_only_op_in_contract() {
    assert_compile_fail_with_sdk(
        "reject_arg_in_contract",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[avm_macros::approval]
pub fn approval() -> u64 {
    avm_sdk::lsig::arg(0).as_u64()
}
"#,
        "only allowed in logic signatures",
    );
}

#[test]
fn rejects_contract_only_op_in_logicsig() {
    assert_compile_fail_with_sdk(
        "reject_log_in_logicsig",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[avm_macros::logicsig]
pub fn bad_sig() -> bool {
    avm_sdk::log(avm_sdk::Bytes::from_slice(b"hello"));
    true
}
"#,
        "only allowed in smart contracts",
    );
}

#[test]
fn rejects_logged_err_in_logicsig() {
    assert_compile_fail_with_sdk(
        "reject_logged_err_in_logicsig",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[avm_macros::logicsig]
pub fn bad_sig() -> bool {
    avm_macros::logged_assert!(avm_sdk::lsig::arg(0).len() > 0, "01");
    true
}
"#,
        "only allowed in smart contracts",
    );
}

#[test]
fn rejects_invalid_box_key_length() {
    assert_compile_fail_with_sdk(
        "reject_empty_box_key",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[avm_macros::approval]
pub fn approval() -> u64 {
    let ok = avm_sdk::BoxRef::new(b"").create(100);
    if ok { 1 } else { 0 }
}
"#,
        "box key constant has invalid length",
    );
    assert_compile_fail_with_sdk(
        "reject_oversized_box_key",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[avm_macros::approval]
pub fn approval() -> u64 {
    let ok = avm_sdk::BoxRef::new(&[b'b'; 65]).create(100);
    if ok { 1 } else { 0 }
}
"#,
        "box key constant has invalid length",
    );
}

#[test]
fn rejects_oversized_state_key_length() {
    assert_compile_fail_with_sdk(
        "reject_oversized_state_key",
        r#"#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[avm_macros::approval]
pub fn approval() -> u64 {
    avm_sdk::GlobalState::<u64>::new(&[b'k'; 65]).get()
}
"#,
        "exceeds 64-byte AVM limit",
    );
}

#[test]
fn rejects_flatten_on_contract_field_with_migration_hint() {
    assert_compile_fail_with_sdk(
        "reject_flatten_contract_field",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{GlobalState, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BaseState {
    #[state(key = "x")]
    fn x(&self) -> GlobalState<u64>;
}

#[contract]
pub struct BadFlattenField {
    #[flatten]
    pub base: LegacyBase,
    #[state(key = "own")]
    pub own: GlobalState<u64>,
}

pub struct LegacyBase {
    pub x: GlobalState<u64>,
}
"#,
        "`#[flatten]` is no longer supported",
    );
}

#[test]
fn rejects_contract_trait_state_method_with_body() {
    assert_compile_fail_with_sdk(
        "reject_state_trait_method_body",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{GlobalState, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadBodyState {
    #[state(key = "x")]
    fn x(&self) -> GlobalState<u64> {
        avm_sdk::GlobalState::<u64>::new(b"x")
    }
}
"#,
        "body",
    );
}

#[test]
fn rejects_contract_trait_state_method_with_parameters() {
    assert_compile_fail_with_sdk(
        "reject_state_trait_method_params",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{GlobalState, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadParamState {
    #[state(key = "x")]
    fn x(&self, extra: u64) -> GlobalState<u64>;
}
"#,
        "parameter",
    );
}

#[test]
fn rejects_contract_trait_state_method_with_mut_receiver() {
    assert_compile_fail_with_sdk(
        "reject_state_trait_method_mut_receiver",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{GlobalState, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadReceiverState {
    #[state(key = "x")]
    fn x(&mut self) -> GlobalState<u64>;
}
"#,
        "&self",
    );
}

#[test]
fn rejects_contract_trait_state_method_with_unsupported_return_type() {
    assert_compile_fail_with_sdk(
        "reject_state_trait_method_return",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::contract;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadReturnState {
    #[state(key = "x")]
    fn x(&self) -> u64;
}
"#,
        "storage handle",
    );
}

#[test]
fn rejects_state_and_method_on_same_contract_trait_item() {
    assert_compile_fail_with_sdk(
        "reject_state_and_method_same_item",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{GlobalState, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadCombinedItem {
    #[state(key = "x")]
    #[method]
    fn x(&self) -> GlobalState<u64>;
}
"#,
        "cannot be applied to the same item",
    );
}

#[test]
fn rejects_required_non_method_helper_in_contract_trait() {
    assert_compile_fail_with_sdk(
        "reject_required_trait_helper",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::contract;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadRequiredHelper {
    fn missing(&self, x: u64);
}
"#,
        "must have a default body",
    );
}

#[test]
fn rejects_bare_in_contract_trait() {
    assert_compile_fail_with_sdk(
        "reject_bare_in_contract_trait",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{bare, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadBareTrait {
    #[bare]
    fn bare_hook(&mut self);
}
"#,
        "`#[bare]`",
    );
}

#[test]
fn rejects_init_in_contract_trait() {
    assert_compile_fail_with_sdk(
        "reject_init_in_contract_trait",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{contract, init};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadInitTrait {
    #[init]
    fn init(&mut self);
}
"#,
        "`#[init]`",
    );
}

#[test]
fn rejects_generic_method_bearing_contract_trait() {
    assert_compile_fail_with_sdk(
        "reject_generic_method_contract_trait",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::contract;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait BadGenericTrait<T> {
    #[method]
    fn ping(&self, x: T);
}
"#,
        "generic contract trait",
    );
}

#[test]
fn rejects_contract_on_non_struct_impl_or_trait() {
    assert_compile_fail_with_sdk(
        "reject_contract_on_fn",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::contract;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub fn not_a_contract() {}
"#,
        "`struct`, `impl` block, or `trait`",
    );
}

#[test]
fn rejects_interfaces_option_on_contract_impl_with_removed_option_diagnostic() {
    assert_compile_fail_with_sdk(
        "reject_interfaces_option",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::contract;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait RemovedInterfacesPeer {
    #[method]
    fn ping(&self) -> u64 { 1 }
}

#[contract]
pub struct RemovedInterfacesContract;

impl RemovedInterfacesPeer for RemovedInterfacesContract {}

#[contract(name = "RemovedInterfacesContract", interfaces = [RemovedInterfacesPeer])]
impl RemovedInterfacesContract {}
"#,
        "`interfaces = [...]` was removed from `#[contract]`",
    );
}

#[test]
fn rejects_duplicate_storage_key_across_state_trait() {
    assert_compile_fail_with_sdk(
        "reject_duplicate_state_trait_key",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{GlobalState, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait DupKeyState {
    #[state(key = "shared")]
    fn trait_value(&self) -> GlobalState<u64>;
}

#[contract]
pub struct DupKeyTraitContract {
    #[state(key = "shared")]
    pub direct_value: GlobalState<u64>,
}

impl DupKeyState for DupKeyTraitContract {}

#[contract]
impl DupKeyTraitContract {
    #[method]
    pub fn ping(&self) -> u64 { 1 }
}
"#,
        "duplicate global state key",
    );
}

#[test]
fn rejects_duplicate_storage_field_across_state_trait() {
    assert_compile_fail_with_sdk(
        "reject_duplicate_state_trait_field",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{GlobalState, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait DupFieldState {
    #[state(key = "trait_key")]
    fn shared(&self) -> GlobalState<u64>;
}

#[contract]
pub struct DupFieldTraitContract {
    #[state(key = "direct_key")]
    pub shared: GlobalState<u64>,
}

impl DupFieldState for DupFieldTraitContract {}

#[contract]
impl DupFieldTraitContract {
    #[method]
    pub fn ping(&self) -> u64 { 1 }
}
"#,
        "duplicate storage field name",
    );
}

#[test]
fn rejects_method_order_on_contract_impl_with_removed_option_diagnostic() {
    for (name, value) in [
        ("reject_method_order_explicit_first", "\"explicit_first\""),
        ("reject_method_order_interfaces_first", "\"interfaces_first\""),
    ] {
        assert_compile_fail_with_sdk(
            name,
            &format!(
                r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::contract;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! {{ avm_sdk::abort() }}

#[contract(name = "BadOrder")]
pub struct BadOrderContract {{}}

#[contract(name = "BadOrder", method_order = {value})]
impl BadOrderContract {{
    #[method]
    pub fn ping(&self) -> u64 {{ 1 }}
}}
"#
            ),
            "`method_order` is no longer supported in `#[contract]`; remove it. ARC-56 methods are compared order-insensitively by name.",
        );
    }
}

#[test]
fn rejects_duplicate_storage_prefix_across_state_trait() {
    assert_compile_fail_with_sdk(
        "reject_duplicate_state_trait_prefix",
        r#"#![no_std]
use core::panic::PanicInfo;
use avm_sdk::{BoxMap, contract};
#[panic_handler]
fn panic(_: &PanicInfo) -> ! { avm_sdk::abort() }

#[contract]
pub trait DupPrefixState {
    #[state(key_prefix = "shared")]
    fn trait_map(&self) -> BoxMap<u64, u64>;
}

#[contract]
pub struct DupPrefixTraitContract {
    #[state(key_prefix = "shared")]
    pub direct_map: BoxMap<u64, u64>,
}

impl DupPrefixState for DupPrefixTraitContract {}

#[contract]
impl DupPrefixTraitContract {
    #[method]
    pub fn ping(&self) -> u64 { 1 }
}
"#,
        "duplicate box map prefix",
    );
}

#[test]
fn rejects_non_zst_contract_shell_with_clear_diagnostic() {
    let root = workspace_root();
    let fixture_src = root.join("tests/fixtures/non_zst_contract_shell.rs");
    let lib_rs = fs::read_to_string(&fixture_src)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", fixture_src.display()));
    assert_compile_fail_with_sdk(
        "reject_non_zst_contract_shell",
        &lib_rs,
        "must be zero-sized",
    );
}
