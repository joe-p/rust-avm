//! Phase 3 integration coverage: composable inner-group builder, generated typed clients with
//! multiple preceding transaction arguments, dynamic/conditional/loop-staged groups, creation
//! receipts, and on_completion update/delete + program-page calls. The typed fixture is
//! compared byte-for-byte with the equivalent hand-written low-level `itxn` fixture.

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

fn compile_fixture(fixture: &str, crate_name: &str) -> (String, Vec<u8>) {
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
    let bin = fs::read(out_dir.join(format!("{crate_name}.approval.bin")))
        .expect("read approval.bin");
    (approval, bin)
}

#[test]
fn group_builder_and_typed_clients_match_lowlevel_itxn_sequences() {
    let (typed, typed_bin) =
        compile_fixture("abi_group_builder", "abi_group_builder_typed");
    let (lowlevel, lowlevel_bin) =
        compile_fixture("abi_group_builder_lowlevel", "abi_group_builder_lowlevel");

    for op in [
        "itxn_begin",
        "itxn_next",
        "itxn_submit",
        "itxn_field OnCompletion",
        "itxn_field ApprovalProgramPages",
        "itxn_field ClearStateProgramPages",
        "itxn_field ExtraProgramPages",
        "itxn_field GlobalNumUint",
        "gitxn 0 CreatedApplicationID",
        "itxn LastLog",
        "gtxns TypeEnum",
        "txn GroupIndex",
    ] {
        assert!(
            typed.contains(op),
            "expected group-builder TEAL to contain `{op}`:\n{typed}"
        );
    }

    // Generated typed clients must resolve these canonical method selectors.
    for (selector, sig) in [
        ("7cf4b4a4", "peer_pay(pay,uint64)uint64"),
        ("68420a37", "peer_multi(pay,axfer,acfg,uint64)(uint64,address)"),
        ("41737a47", "peer_record(uint64)(uint64,address)"),
        ("0045ff6c", "peer_touch(uint64)void"),
    ] {
        assert!(
            typed.contains(selector),
            "expected selector `{selector}` ({sig}) in approval TEAL:\n{typed}"
        );
    }

    // Router reverse-offset decoding for the 3 preceding transaction params of
    // `peer_multi(pay, axfer, acfg, uint64)`: emitted declaration order is pay@-3,
    // axfer@-2, acfg@-1, matching `.txns((pay, axfer, acfg))`.
    let multi_decode = "    txn GroupIndex\n    pushint 3\n    -\n    dup\n    gtxns TypeEnum\n    intc_0 // 1\n    ==\n    assert\n    txn GroupIndex\n    pushint 2\n    -\n    dup\n    gtxns TypeEnum\n    pushint 4\n    ==\n    assert\n    txn GroupIndex\n    intc_0 // 1\n    -\n    dup\n    gtxns TypeEnum\n    pushint 3\n    ==\n    assert";
    assert!(
        typed.contains(multi_decode),
        "router reverse-offset txn decode order mismatch (expected pay@-3, axfer@-2, acfg@-1):\n{typed}"
    );

    // No un-inlined helper subroutines/closures should survive in emitted TEAL.
    assert!(!typed.contains("callsub"), "unexpected callsub in typed fixture TEAL");
    assert!(!lowlevel.contains("callsub"), "unexpected callsub in low-level fixture TEAL");

    // Assembled approval bytecode must match the equivalent hand-written low-level `itxn`
    // sequence byte-for-byte (TEAL block placement for dynamic branches may differ while the
    // assembled bytecode is identical).
    assert_eq!(
        typed_bin, lowlevel_bin,
        "typed group-builder approval bytecode differs from equivalent hand-written low-level itxn sequence"
    );
}

#[test]
fn dynamic_first_push_if_group_compiles_without_closures_or_arrays() {
    let (teal, _) = compile_fixture("abi_group_dynamic_first", "abi_group_dynamic_first");
    assert!(teal.contains("itxn_begin"));
    assert!(teal.contains("itxn_next"));
    assert!(teal.contains("itxn_submit"));
    assert!(!teal.contains("callsub"));
}
