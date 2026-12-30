//! Integration coverage for Phase 1 typed inner-transaction builders and `AbiCall`
//! application-call fields: verifies the builder fixture compiles to the exact same TEAL as
//! the equivalent hand-written low-level `itxn` sequences.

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

fn compile_fixture(fixture: &str, crate_name: &str) -> String {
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

    fs::read_to_string(out_dir.join(format!("{crate_name}.approval.teal")))
        .expect("read approval.teal")
}

#[test]
fn abi_txn_builders_match_lowlevel_itxn_sequences() {
    let typed = compile_fixture("abi_txn_builders", "abi_txn_builders_typed");
    let lowlevel = compile_fixture("abi_txn_builders_lowlevel", "abi_txn_builders_lowlevel");

    for op in [
        "itxn_field Sender",
        "itxn_field Receiver",
        "itxn_field CloseRemainderTo",
        "itxn_field XferAsset",
        "itxn_field AssetSender",
        "itxn_field AssetCloseTo",
        "itxn_field ConfigAssetDefaultFrozen",
        "itxn_field ConfigAssetMetadataHash",
        "itxn_field FreezeAssetFrozen",
        "itxn_field VotePK",
        "itxn_field SelectionPK",
        "itxn_field VoteKeyDilution",
        "itxn_field Nonparticipation",
        "itxn_field StateProofPK",
        "itxn_field ApprovalProgram",
        "itxn_field ApprovalProgramPages",
        "itxn_field ClearStateProgram",
        "itxn_field ClearStateProgramPages",
        "itxn_field ExtraProgramPages",
        "itxn_field GlobalNumUint",
        "itxn_field LocalNumByteSlice",
        "itxn_field OnCompletion",
        "itxn_field Accounts",
        "itxn_field Assets",
        "itxn_field Applications",
        "itxn_field RejectVersion",
        "itxn_field Note",
        "itxn_field RekeyTo",
    ] {
        assert!(
            typed.contains(op),
            "expected builder TEAL to contain `{op}`:\n{typed}"
        );
    }

    assert_eq!(
        typed, lowlevel,
        "typed builder TEAL differs from equivalent low-level itxn sequence"
    );
}
