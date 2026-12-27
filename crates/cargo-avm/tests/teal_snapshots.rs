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

/// Invalidates only `crate_name`'s cached artifacts inside `target_dir` so `core` and
/// `compiler_builtins` remain cached while the contract crate always rebuilds against the
/// latest `librustc_codegen_avm.so`.
fn invalidate_crate_cache(target_dir: &Path, mode: &str, crate_name: &str) {
    let profile_dir = target_dir.join("avm-unknown-unknown").join(mode);
    let _ = fs::remove_dir_all(profile_dir.join("build").join(crate_name));
    let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.approval.teal")));
    let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.clear.teal")));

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

/// Compiles a contract crate at `manifest_path` using `cargo-avm` (sharing a common
/// `CARGO_TARGET_DIR` so `core` and `compiler_builtins` are only built once) and returns
/// `(approval_teal, optional_clear_teal)`.
fn compile_manifest_to_teal(
    manifest_path: &Path,
    crate_name: &str,
    debug: bool,
) -> (String, Option<String>) {
    let root = workspace_root();
    let cargo_avm = env!("CARGO_BIN_EXE_cargo-avm");
    let backend = backend_path();
    let shared_target_dir = root.join("target/avm-snapshot-target");
    let mode = if debug { "debug" } else { "release" };
    let out_dir = root
        .join("target/test-out/snapshots")
        .join(format!("{crate_name}_{mode}"));
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, mode, crate_name);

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

    let approval_name = format!("{crate_name}.approval.teal");
    let clear_name = format!("{crate_name}.clear.teal");

    let approval = read_artifact(&out_dir, &shared_target_dir, mode, &approval_name)
        .unwrap_or_else(|| panic!("missing {approval_name}"));
    let clear = read_artifact(&out_dir, &shared_target_dir, mode, &clear_name);
    (approval, clear)
}

fn read_artifact(
    out_dir: &Path,
    shared_target_dir: &Path,
    mode: &str,
    file_name: &str,
) -> Option<String> {
    let out_file = out_dir.join(file_name);
    if out_file.exists() {
        return Some(fs::read_to_string(&out_file).expect("read teal from out_dir"));
    }
    let target_profile_dir = shared_target_dir.join("avm-unknown-unknown").join(mode);
    let found = find_file_named(&target_profile_dir.join("build"), file_name)
        .or_else(|| find_file_named(&target_profile_dir, file_name))?;
    Some(fs::read_to_string(found).expect("read teal from target dir"))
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

/// Stages `tests/fixtures/<fixture>.rs` as a standalone `#![no_std]` contract crate in
/// `target/test-fixtures/<crate_name>` and compiles it to TEAL.
fn compile_fixture(fixture: &str, crate_name: &str, debug: bool) -> (String, Option<String>) {
    let root = workspace_root();
    let fixture_src = root.join("tests/fixtures").join(format!("{fixture}.rs"));
    let lib_rs = fs::read_to_string(&fixture_src)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", fixture_src.display()));

    let fixture_dir = root.join("target/test-fixtures").join(crate_name);
    let src_dir = fixture_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create fixture src dir");

    let macros_path = root.join("crates/avm-macros");
    let cargo_toml = format!(
        r#"[package]
name = "{crate_name}"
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

    compile_manifest_to_teal(&fixture_dir.join("Cargo.toml"), crate_name, debug)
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
    let (teal, _) = compile_manifest_to_teal(&manifest, "hello_arith", false);
    assert_teal_snapshot!("hello_arith_release", teal);
}

#[test]
fn snapshot_hello_arith_debug() {
    let manifest = workspace_root().join("examples/hello_arith/Cargo.toml");
    let (teal, _) = compile_manifest_to_teal(&manifest, "hello_arith", true);
    assert_teal_snapshot!("hello_arith_debug", teal);
}

#[test]
fn snapshot_branching_arith() {
    let (teal, _) = compile_fixture("branching_arith", "branching_arith", false);
    assert_teal_snapshot!("branching_arith", teal);
}

#[test]
fn snapshot_switch_dense() {
    let (teal, _) = compile_fixture("switch_dense", "switch_dense", false);
    assert!(
        teal.contains("    switch "),
        "expected dense match to emit AVM `switch` jump table:\n{teal}"
    );
    assert_teal_snapshot!("switch_dense", teal);
}

#[test]
fn snapshot_switch_sparse_and_single_int() {
    let (teal, _) = compile_fixture("switch_sparse", "switch_sparse", false);
    assert!(
        !teal.contains("    switch "),
        "sparse match should not emit a huge jump table:\n{teal}"
    );
    assert_teal_snapshot!("switch_sparse", teal);
}

#[test]
fn snapshot_while_loop_sum() {
    let (teal, _) = compile_fixture("while_loop_sum", "while_loop_sum", false);
    assert_teal_snapshot!("while_loop_sum", teal);
}

#[test]
fn snapshot_while_loop_sum_debug() {
    let (teal, _) = compile_fixture("while_loop_sum", "while_loop_sum_dbg", true);
    // Overflow checks in debug mode must be fused into native AVM `+`, not `pushint 0; !; assert`.
    assert!(
        !teal.contains("    assert\n"),
        "expected u64 overflow checks in debug loop to fuse into native AVM `+`:\n{teal}"
    );
    assert_teal_snapshot!("while_loop_sum_debug", teal);
}

#[test]
fn snapshot_recursive_factorial() {
    let (teal, _) = compile_fixture("recursive_factorial", "recursive_factorial", false);
    assert_teal_snapshot!("recursive_factorial", teal);
}

#[test]
fn snapshot_panic_collapse() {
    let (teal, _) = compile_fixture("panic_collapse", "panic_collapse", false);
    assert!(
        teal.contains("    err\n"),
        "expected panic branches to collapse to `err`:\n{teal}"
    );
    assert!(
        !teal.contains("fmt"),
        "core::fmt must be completely dead-stripped from emitted TEAL:\n{teal}"
    );
    assert_teal_snapshot!("panic_collapse", teal);
}

#[test]
fn snapshot_dual_entry_and_sub64_debug() {
    let (approval, clear) = compile_fixture("dual_entry_sub64", "dual_entry_sub64", true);
    let clear = clear.expect("expected dual_entry_sub64.clear.teal");
    assert!(
        approval.contains("pushint 255\n    <=\n    assert\n"),
        "expected u8 checked add in debug mode to guard <= 255:\n{approval}"
    );
    assert!(
        clear.starts_with("#pragma version 11\ncallsub clear\npushint 1\nreturn\n"),
        "expected void clear entry trampoline:\n{clear}"
    );
    assert_teal_snapshot!("dual_entry_sub64_approval", approval);
    assert_teal_snapshot!("dual_entry_sub64_clear", clear);
}
