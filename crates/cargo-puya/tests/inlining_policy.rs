//! Focused regression tests for Phase 2 inlining policy and shared helper hygiene.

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
    let backend = backend_dir.join(lib_name);
    assert!(
        backend.exists(),
        "expected codegen backend at {} — run `cargo build` first",
        backend.display()
    );
    backend
}

fn invalidate_crate_cache(target_dir: &Path, crate_name: &str) {
    let profile_dir = target_dir.join("puya-unknown-unknown/release");
    let _ = fs::remove_dir_all(profile_dir.join("build").join(crate_name));
    for ext in [
        "approval.teal",
        "approval.teal.map",
        "clear.teal",
        "clear.teal.map",
        "lsig.teal",
        "lsig.teal.map",
        "arc56.json",
    ] {
        let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.{ext}")));
    }
}

fn compile_fixture(fixture: &str, crate_name: &str) -> String {
    let root = workspace_root();
    let lib_rs = fs::read_to_string(root.join("tests/fixtures").join(format!("{fixture}.rs")))
        .expect("read fixture");
    let fixture_dir = root.join("target/test-fixtures").join(crate_name);
    let src_dir = fixture_dir.join("src");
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
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write src/lib.rs");

    let shared_target_dir = root.join("target/puya-snapshot-target");
    invalidate_crate_cache(&shared_target_dir, crate_name);
    let out_dir = root.join("target/test-out/inlining_policy").join(crate_name);
    let _ = fs::remove_dir_all(&out_dir);
    fs::create_dir_all(&out_dir).expect("create out dir");

    let output = Command::new(env!("CARGO_BIN_EXE_cargo-puya"))
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(fixture_dir.join("Cargo.toml"))
        .arg("--backend")
        .arg(backend_path())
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
    let approval = out_dir.join(format!("{crate_name}.approval.teal"));
    fs::read_to_string(&approval)
        .unwrap_or_else(|e| panic!("missing {}: {e}", approval.display()))
}

#[test]
fn unannotated_helper_remains_one_shared_subroutine() {
    let teal = compile_fixture("inlining_policy", "inlining_policy");
    let helper_defs: Vec<&str> = teal
        .lines()
        .filter(|l| l.starts_with("mix_") && l.ends_with(':') && !l.contains("_block@"))
        .collect();
    assert_eq!(
        helper_defs.len(),
        1,
        "expected unannotated helper `mix` to stay one shared subroutine:\n{teal}"
    );
    let helper = helper_defs[0].trim_end_matches(':');
    let calls = teal
        .lines()
        .filter(|l| l.trim() == format!("callsub {helper}"))
        .count();
    assert!(
        calls >= 2,
        "expected helper `{helper}` to be called from both methods (got {calls} calls):\n{teal}"
    );
}

#[test]
fn constant_txna_application_args_fold_to_immediates() {
    let teal = compile_fixture("inlining_policy", "inlining_policy");
    assert!(
        teal.contains("    txna ApplicationArgs 3\n"),
        "expected constant-index arg read to fold to `txna ApplicationArgs 3`:\n{teal}"
    );
    assert!(
        !teal.contains("txnas ApplicationArgs"),
        "constant-index transaction argument wrappers must not regress to dynamic `txnas`:\n{teal}"
    );
}
