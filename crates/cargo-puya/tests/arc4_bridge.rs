//! Focused integration test for ARC-4 bridge round-trip elimination.
//!
//! Compiles a tiny contract whose state read logs an `#[arc4_struct]` value and whose
//! ABI method echoes a struct argument. Both paths should keep strict length validation
//! but eliminate the decoded-value re-encode round trip (so no `itob`/`extract_uint64`
//! reconstruction ops remain).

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
        "clear.teal",
        "clear.teal.map",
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

#[test]
fn arc4_bridge_eliminates_encode_decode_round_trips() {
    const CRATE_NAME: &str = "arc4_bridge_roundtrip";
    let root = workspace_root();
    let fixture_src = root
        .join("tests/fixtures")
        .join(format!("{CRATE_NAME}.rs"));
    let lib_rs = fs::read_to_string(&fixture_src)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", fixture_src.display()));

    let fixture_dir = root.join("target/test-fixtures").join(CRATE_NAME);
    let src_dir = fixture_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create fixture src dir");
    let macros_path = root.join("crates/puya-macros");
    let sdk_path = root.join("crates/puya-sdk");
    let cargo_toml = format!(
        r#"[package]
name = "{CRATE_NAME}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
puya-macros = {{ path = "{}" }}
puya-sdk = {{ path = "{}" }}

[workspace]
"#,
        macros_path.display(),
        sdk_path.display(),
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write fixture Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write fixture src/lib.rs");

    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend = backend_path();
    let shared_target_dir = root.join("target/puya-snapshot-target");
    let out_dir = root.join("target/test-out").join(CRATE_NAME);
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, CRATE_NAME);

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
        "cargo-puya build failed for `{CRATE_NAME}`:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let teal = fs::read_to_string(out_dir.join(format!("{CRATE_NAME}.approval.teal")))
        .expect("read approval.teal");

    // Strict validation remains on the ABI echo path (16-byte struct argument).
    assert!(
        teal.contains("pushint 16") && teal.contains("assert"),
        "expected strict ARC-4 validation in TEAL:\n{teal}"
    );
    // State read still uses app_global_get_ex + log.
    assert!(teal.contains("app_global_get_ex"), "missing state read:\n{teal}");
    assert!(teal.contains("    log\n"), "missing log op:\n{teal}");
    // Encode/decode round trips are eliminated: no integer encode/decode reconstruction.
    assert!(
        !teal.contains("itob"),
        "expected encode(decode(raw)) to be eliminated (found itob):\n{teal}"
    );
    assert!(
        !teal.contains("extract_uint64"),
        "expected structural decode to be eliminated (found extract_uint64):\n{teal}"
    );
    assert!(
        !teal.contains("btoi"),
        "expected structural decode to be eliminated (found btoi):\n{teal}"
    );
}
