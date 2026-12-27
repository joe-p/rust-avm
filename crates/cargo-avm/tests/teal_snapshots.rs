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
    let backend = backend_dir.join(lib_name);
    assert!(
        backend.exists(),
        "expected codegen backend at {} — run `cargo build` first",
        backend.display()
    );
    backend
}

/// Compiles a contract crate at `manifest_path` using `cargo-avm` (sharing a common
/// `CARGO_TARGET_DIR` so `core` and `compiler_builtins` are only built once) and returns
/// the emitted `<crate_name>.approval.teal` source.
fn compile_manifest_to_approval_teal(
    manifest_path: &Path,
    crate_name: &str,
    debug: bool,
) -> String {
    let root = workspace_root();
    let cargo_avm = env!("CARGO_BIN_EXE_cargo-avm");
    let backend = backend_path();
    let shared_target_dir = root.join("target/avm-snapshot-target");
    let mode = if debug { "debug" } else { "release" };
    let out_dir = root
        .join("target/test-out/snapshots")
        .join(format!("{crate_name}_{mode}"));
    let _ = fs::remove_dir_all(&out_dir);

    let mut cmd = Command::new(cargo_avm);
    cmd.env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(manifest_path)
        .arg("--backend")
        .arg(&backend)
        .arg("--out-dir")
        .arg(&out_dir);

    if debug {
        cmd.arg("--debug");
    }

    let output = cmd.output().expect("invoke cargo-avm");
    assert!(
        output.status.success(),
        "cargo-avm build failed for `{crate_name}` ({mode}):\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    // cargo-avm writes artifacts into CARGO_TARGET_DIR when overridden; also check there
    // if not yet copied into out_dir.
    let approval_name = format!("{crate_name}.approval.teal");
    let out_file = out_dir.join(&approval_name);
    if out_file.exists() {
        return fs::read_to_string(&out_file).expect("read approval.teal");
    }

    // Fallback: locate in shared_target_dir/avm-unknown-unknown/<mode>/
    let target_profile_dir = shared_target_dir.join("avm-unknown-unknown").join(mode);
    let found = find_file_named(&target_profile_dir, &approval_name)
        .unwrap_or_else(|| panic!("missing {approval_name} under {}", target_profile_dir.display()));
    fs::read_to_string(found).expect("read approval.teal from target dir")
}

fn find_file_named(dir: &Path, file_name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_file_named(&path, file_name) {
                return Some(found);
            }
        } else if path.file_name().and_then(|s| s.to_str()) == Some(file_name) {
            return Some(path);
        }
    }
    None
}

/// Writes an inline `#![no_std]` Rust contract fixture into `target/test-fixtures/<name>`
/// and compiles it to TEAL.
fn compile_inline_fixture(name: &str, lib_rs: &str, debug: bool) -> String {
    let root = workspace_root();
    let fixture_dir = root.join("target/test-fixtures").join(name);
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
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write fixture Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write fixture src/lib.rs");

    compile_manifest_to_approval_teal(&fixture_dir.join("Cargo.toml"), name, debug)
}

macro_rules! assert_teal_snapshot {
    ($name:expr, $teal:expr) => {{
        let snapshot_dir = workspace_root().join("tests/snapshots");
        insta::with_settings!({
            snapshot_path => snapshot_dir,
            prepend_module_to_snapshot => false,
        }, {
            insta::assert_snapshot!($name, $teal);
        });
    }};
}

#[test]
fn snapshot_hello_arith_release() {
    let manifest = workspace_root().join("examples/hello_arith/Cargo.toml");
    let teal = compile_manifest_to_approval_teal(&manifest, "hello_arith", false);
    assert_teal_snapshot!("hello_arith_release", teal);
}

#[test]
fn snapshot_hello_arith_debug() {
    let manifest = workspace_root().join("examples/hello_arith/Cargo.toml");
    let teal = compile_manifest_to_approval_teal(&manifest, "hello_arith", true);
    assert_teal_snapshot!("hello_arith_debug", teal);
}

#[test]
fn snapshot_branching_arith() {
    let teal = compile_inline_fixture(
        "branching_arith",
        r#"#![no_std]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn max_or_sum(a: u64, b: u64) -> u64 {
    if a > b {
        a - b
    } else {
        a + b
    }
}

#[avm_macros::approval]
pub fn approval() -> u64 {
    max_or_sum(12, 30)
}
"#,
        false,
    );
    assert_teal_snapshot!("branching_arith", teal);
}
