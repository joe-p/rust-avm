//! Integration tests for generated typed C2C call clients from `#[puya_sdk::contract]` traits
//! and `#[contract]` inherent methods: exact selector parity (including `name`/`abi` overrides),
//! packed >15 ABI args, resource-index references, raw identifiers, all submit/fee/txns
//! forms, cross-crate trait/type usage, cross-crate contract-trait discovery, method-bearing
//! supertrait clients, and compile-fail diagnostics for unsupported method declarations.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn backend_path() -> PathBuf {
    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend_dir = PathBuf::from(cargo_puya)
        .parent()
        .expect("profile dir")
        .to_path_buf();
    let lib_name = if cfg!(target_os = "macos") {
        "librustc_codegen_puya.dylib"
    } else if cfg!(target_os = "windows") {
        "rustc_codegen_puya.dll"
    } else {
        "librustc_codegen_puya.so"
    };
    backend_dir.join(lib_name)
}

fn invalidate_crate_cache(target_dir: &Path, crate_name: &str) {
    let profile_dir = target_dir.join("puya-unknown-unknown/release");
    let _ = fs::remove_dir_all(profile_dir.join("build").join(crate_name));
    for ext in [
        "approval.teal",
        "approval.teal.map",
        "approval.bin",
        "clear.teal",
        "clear.teal.map",
        "clear.bin",
        "arc56.json",
    ] {
        let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.{ext}")));
    }
    let fp_dir = profile_dir.join(".fingerprint");
    let prefix = format!("{crate_name}-");
    if let Ok(entries) = fs::read_dir(&fp_dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str()
                && name.starts_with(&prefix)
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Normalizes `main_block@<n>` labels to appearance-order placeholders so TEAL instruction
/// identity can be compared independently of internal block-number allocation.
fn normalize_teal_block_labels(teal: &str) -> String {
    let mut out = String::with_capacity(teal.len());
    let mut rest = teal;
    let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    while let Some(pos) = rest.find("main_block@") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + "main_block@".len()..];
        let digits = after
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after.len());
        let label = &after[..digits];
        let next_id = seen.len();
        let id = *seen.entry(label).or_insert(next_id);
        out.push_str("main_block@");
        out.push_str(&format!("B{id}"));
        rest = &after[digits..];
    }
    out.push_str(rest);
    out
}

fn compile_fixture(fixture: &str, crate_name: &str) -> (String, String) {
    let root = workspace_root();
    let fixture_src = root.join("tests/fixtures").join(format!("{fixture}.rs"));
    let lib_rs = fs::read_to_string(&fixture_src)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", fixture_src.display()));

    let fixture_dir = root.join("target/test-fixtures").join(crate_name);
    let src_dir = fixture_dir.join("src");
    let _ = fs::remove_dir_all(&fixture_dir);
    fs::create_dir_all(&src_dir).expect("create fixture src dir");

    let cargo_toml = format!(
        r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
puya-macros = {{ path = "{}" }}
puya-sdk = {{ path = "{}" }}

[workspace]
"#,
        root.join("crates/puya-macros").display(),
        root.join("crates/puya-sdk").display(),
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write fixture Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write fixture src/lib.rs");

    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend = backend_path();
    let shared_target_dir = root.join("target/puya-snapshot-target");
    let out_dir = root.join("target/test-out").join(crate_name);
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, crate_name);

    let output = Command::new(cargo_puya)
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(fixture_dir.join("Cargo.toml"))
        .arg("--backend")
        .arg(&backend)
        .arg("--out-dir")
        .arg(&out_dir)
        .output()
        .expect("invoke cargo-puya");
    assert!(
        output.status.success(),
        "cargo-puya build failed for `{crate_name}`:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let approval = fs::read_to_string(out_dir.join(format!("{crate_name}.approval.teal")))
        .expect("read approval.teal");
    let arc56 = fs::read_to_string(out_dir.join(format!("{crate_name}.arc56.json")))
        .expect("read arc56.json");
    (approval, arc56)
}

#[test]
fn generated_clients_match_handwritten_calls_and_selectors() {
    let (generated, arc56) = compile_fixture("typed_abi_clients", "typed_abi_clients");
    let (handwritten, _) =
        compile_fixture("typed_abi_clients_hand", "typed_abi_clients_hand");

    assert_eq!(
        normalize_teal_block_labels(&generated),
        normalize_teal_block_labels(&handwritten),
        "generated client approval TEAL differs from equivalent hand-written AbiCall/selector! calls"
    );

    // Expected selectors (SHA-512/256 canonical signature prefixes).
    let expected = [
        ("bc4206ed", "deposit(pay,uint64,address)(uint64,address)"),
        ("fcb1d850", "swap(pay,axfer,uint64)uint64"),
        ("93a5ae9e", "renamed_echo(byte[])byte[]"),
        ("f2e64c80", "custom_override(uint64)uint64"),
        ("fa0ab008", "index_resources(...)uint64"),
        ("73bc9a54", "value_resources(uint64,address,uint64)uint64"),
        ("07a08bf6", "packed(17x uint64)uint64"),
        ("e83a87ab", "noop()void"),
        ("188b8fb4", "ping()void"),
        ("2c62dc4a", "raw_ident(uint64)uint64"),
        ("20409c11", "inherent_echo(uint64)uint64"),
        ("f8490d82", "inherent_override(uint64)uint64"),
    ];
    for (selector, sig) in expected {
        assert!(
            generated.contains(selector),
            "generated approval TEAL missing expected selector `{selector}` ({sig}):\n{generated}"
        );
    }
    assert!(
        !generated.contains("0d705b66"),
        "`abi = \"...\"` override leaked inferred `custom(uint64)uint64` selector:\n{generated}"
    );

    // Referenced call ops for txn prefixes, packed args, and resource-index lists.
    for op in [
        "itxn_field ApplicationArgs",
        "itxn_field TypeEnum",
        "itxn_field Accounts",
        "itxn_field Assets",
        "itxn_field Applications",
    ] {
        assert!(
            generated.contains(op),
            "generated approval TEAL missing `{op}`:\n{generated}"
        );
    }

    // ARC-56 includes trait methods plus explicit contract methods (array order is not
    // semantically significant).
    for name in [
        "deposit",
        "swap",
        "renamed_echo",
        "custom",
        "index_resources",
        "value_resources",
        "packed",
        "noop",
        "ping",
        "raw_ident",
        "call_deposit",
        "call_swap",
        "selector_checks",
    ] {
        assert!(
            arc56.contains(&format!("\"name\": \"{name}\"")),
            "ARC-56 missing method `{name}`:\n{arc56}"
        );
    }
    assert!(
        !arc56.contains("\"name\": \"echo\""),
        "`#[method(name = \"renamed_echo\")]` leaked Rust name:\n{arc56}"
    );
}

fn assert_client_compile_fail(name: &str, lib_rs: &str, expected_err_substr: &str) {
    let root = workspace_root();
    let fixture_dir = root
        .join("target/test-fixtures/typed-abi-client-compile-fail")
        .join(name);
    let src_dir = fixture_dir.join("src");
    let _ = fs::remove_dir_all(&fixture_dir);
    fs::create_dir_all(&src_dir).expect("create fixture src dir");

    let cargo_toml = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
puya-macros = {{ path = "{}" }}
puya-sdk = {{ path = "{}" }}

[workspace]
"#,
        root.join("crates/puya-macros").display(),
        root.join("crates/puya-sdk").display(),
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write src/lib.rs");

    let shared_target_dir = root.join("target/puya-snapshot-target");
    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend = backend_path();
    invalidate_crate_cache(&shared_target_dir, name);

    let output = Command::new(cargo_puya)
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(fixture_dir.join("Cargo.toml"))
        .arg("--backend")
        .arg(&backend)
        .output()
        .expect("invoke cargo-puya");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "expected `{name}` to fail compilation, but it succeeded!\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains(expected_err_substr),
        "expected stderr for `{name}` to contain `{expected_err_substr}`, got:\n{stderr}"
    );
}

const COMMON_PREFIX: &str = "#![no_std]\n";

#[test]
fn rejects_generic_contract_trait() {
    let src = format!(
        "{COMMON_PREFIX}
#[puya_sdk::contract]
pub trait BadGeneric<T> {{
    #[method]
    fn ping(&self, x: T);
}}
"
    );
    assert_client_compile_fail(
        "client_fail_generic_trait",
        &src,
        "generic contract trait `BadGeneric`",
    );
}

#[test]
fn rejects_generic_method() {
    let src = format!(
        "{COMMON_PREFIX}
#[puya_sdk::contract]
pub trait BadGenericMethod {{
    #[method]
    fn ping<T>(&self, x: T);
}}
"
    );
    assert_client_compile_fail(
        "client_fail_generic_method",
        &src,
        "generic ABI method `BadGenericMethod::ping` is not supported",
    );
}

#[test]
fn rejects_where_clause() {
    let src = format!(
        "{COMMON_PREFIX}
#[puya_sdk::contract]
pub trait BadWhere {{
    #[method]
    fn ping(&self, x: u64) -> u64 where u64: Copy;
}}
"
    );
    assert_client_compile_fail(
        "client_fail_where",
        &src,
        "`where` clauses on ABI method `BadWhere::ping` are not supported",
    );
}

#[test]
fn rejects_async_method() {
    let src = format!(
        "{COMMON_PREFIX}
#[puya_sdk::contract]
pub trait BadAsync {{
    #[method]
    async fn ping(&self);
}}
"
    );
    assert_client_compile_fail(
        "client_fail_async",
        &src,
        "`async` ABI method `BadAsync::ping` is not supported",
    );
}

#[test]
fn rejects_too_many_transaction_params() {
    let params: Vec<String> = (0..16).map(|i| format!("p{i}: puya_sdk::gtxn::PaymentTxn")).collect();
    let src = format!(
        "{COMMON_PREFIX}
#[puya_sdk::contract]
pub trait BadTxns {{
    #[method]
    fn many(&self, {});
}}
",
        params.join(", ")
    );
    assert_client_compile_fail(
        "client_fail_txn_count",
        &src,
        "supports at most 15 transaction parameters",
    );
}

#[test]
fn rejects_too_many_abi_args() {
    let params: Vec<String> = (0..27).map(|i| format!("a{i}: u64")).collect();
    let src = format!(
        "{COMMON_PREFIX}
#[puya_sdk::contract]
pub trait BadArgs {{
    #[method]
    fn many(&self, {});
}}
",
        params.join(", ")
    );
    assert_client_compile_fail(
        "client_fail_abi_count",
        &src,
        "supports at most 26 ABI arguments",
    );
}

#[test]
fn rejects_non_method_required_trait_item() {
    let src = format!(
        "{COMMON_PREFIX}
#[puya_sdk::contract]
pub trait BadRequired {{
    fn missing(&self, x: u64);
}}
"
    );
    assert_client_compile_fail(
        "client_fail_required_item",
        &src,
        "must have a default body",
    );
}

#[test]
fn cross_crate_contract_trait_client_and_arc56_composition() {
    let root = workspace_root();
    let common_src = fs::read_to_string(root.join("tests/fixtures/typed_abi_clients_common.rs"))
        .expect("read common fixture");
    let caller_src = fs::read_to_string(root.join("tests/fixtures/typed_abi_clients_caller.rs"))
        .expect("read caller fixture");

    let base = root.join("target/test-fixtures/typed_abi_client_cross");
    let _ = fs::remove_dir_all(&base);
    let common_dir = base.join("common");
    let caller_dir = base.join("caller");
    fs::create_dir_all(common_dir.join("src")).expect("create common src dir");
    fs::create_dir_all(caller_dir.join("src")).expect("create caller src dir");

    let common_toml = format!(
        r#"[package]
name = "typed_abi_common"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["rlib"]

[dependencies]
puya-macros = {{ path = "{}" }}
puya-sdk = {{ path = "{}" }}

[workspace]
"#,
        root.join("crates/puya-macros").display(),
        root.join("crates/puya-sdk").display(),
    );
    fs::write(common_dir.join("Cargo.toml"), common_toml).expect("write common Cargo.toml");
    fs::write(common_dir.join("src/lib.rs"), common_src).expect("write common lib.rs");

    let caller_toml = format!(
        r#"[package]
name = "typed_abi_caller"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
puya-macros = {{ path = "{}" }}
puya-sdk = {{ path = "{}" }}
typed_abi_common = {{ path = "{}" }}

[workspace]
"#,
        root.join("crates/puya-macros").display(),
        root.join("crates/puya-sdk").display(),
        common_dir.display(),
    );
    fs::write(caller_dir.join("Cargo.toml"), caller_toml).expect("write caller Cargo.toml");
    fs::write(caller_dir.join("src/lib.rs"), caller_src).expect("write caller lib.rs");

    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend = backend_path();
    let shared_target_dir = root.join("target/puya-snapshot-target");
    let out_dir = root.join("target/test-out/typed_abi_client_cross");
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, "typed_abi_common");
    invalidate_crate_cache(&shared_target_dir, "typed_abi_caller");

    let output = Command::new(cargo_puya)
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(caller_dir.join("Cargo.toml"))
        .arg("--backend")
        .arg(&backend)
        .arg("--out-dir")
        .arg(&out_dir)
        .output()
        .expect("invoke cargo-puya");
    assert!(
        output.status.success(),
        "cargo-puya cross-crate build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let approval = fs::read_to_string(out_dir.join("typed_abi_caller.approval.teal"))
        .expect("read caller approval.teal");
    let arc56 = fs::read_to_string(out_dir.join("typed_abi_caller.arc56.json"))
        .expect("read caller arc56.json");

    for (selector, sig) in [
        ("bc4206ed", "deposit(pay,uint64,address)(uint64,address)"),
        ("8fc713a7", "ext_echo(byte[])byte[]"),
        ("188b8fb4", "ping()void"),
        ("2ccfab26", "forward_deposit(...)"),
        ("5a52ce36", "forward_echo(...)"),
        ("50c3a887", "forward_ping(...)"),
        ("594ba2af", "local_method(uint64)uint64"),
        ("434772fe", "selector_check()void"),
    ] {
        assert!(
            approval.contains(selector),
            "cross-crate caller approval TEAL missing selector `{selector}` ({sig}):\n{approval}"
        );
    }

    // External contract-trait methods and state getters must be discovered even though the
    // trait is defined in another crate; method array order is not semantically significant.
    for name in [
        "deposit",
        "bump_ext",
        "ext_echo",
        "ping",
        "forward_deposit",
        "forward_echo",
        "forward_ping",
        "local_method",
        "selector_check",
    ] {
        let pattern = format!("\"name\": \"{name}\"");
        assert!(
            arc56.contains(&pattern),
            "cross-crate ARC-56 missing method `{name}`:\n{arc56}"
        );
    }
    assert!(
        arc56.contains(
            "\"ext_counter\": { \"key\": \"ZXh0X2NvdW50ZXI=\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }"
        ),
        "cross-crate trait state getter missing from ARC-56:\n{arc56}"
    );
    assert!(
        arc56.contains("\"global\": { \"ints\": 1, \"bytes\": 0 }"),
        "cross-crate trait state schema totals missing:\n{arc56}"
    );
    assert!(
        approval.contains("252441dc"),
        "cross-crate trait default method selector missing from approval TEAL:\n{approval}"
    );
    assert!(
        !arc56.contains("\"name\": \"echo\""),
        "`#[method(name = \"ext_echo\")]` leaked Rust name into cross-crate ARC-56:\n{arc56}"
    );
}

#[test]
fn generated_clients_for_method_bearing_supertraits_compile_and_emit_selectors() {
    let (approval, arc56) = compile_fixture(
        "trait_contract_supertrait_client",
        "trait_contract_supertrait_client",
    );

    for (selector, sig) in [
        ("619220c5", "base_ping(uint64)uint64"),
        ("6427344a", "derived_ping(uint64)uint64"),
        ("a741978f", "call_base(uint64,uint64)uint64"),
        ("5fd3f642", "call_derived(uint64,uint64)uint64"),
        ("434772fe", "selector_check()void"),
    ] {
        assert!(
            approval.contains(selector),
            "supertrait client approval TEAL missing selector `{selector}` ({sig}):\n{approval}"
        );
    }

    for name in [
        "base_ping",
        "derived_ping",
        "call_base",
        "call_derived",
        "selector_check",
    ] {
        assert!(
            arc56.contains(&format!("\"name\": \"{name}\"")),
            "supertrait client ARC-56 missing method `{name}`:\n{arc56}"
        );
    }
    assert!(
        arc56.contains(
            "\"x\": { \"key\": \"eA==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }"
        ),
        "supertrait state getter missing from ARC-56:\n{arc56}"
    );
}
