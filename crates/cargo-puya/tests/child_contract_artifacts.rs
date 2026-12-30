//! Integration coverage for the Phase 5A `cargo-puya` child-contract artifact pipeline:
//! build ordering, deterministic artifact discovery/env vars, parent cache invalidation
//! on child source/backend changes, and actionable cycle/missing-artifact diagnostics.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::Duration;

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
    for suffix in [
        "approval.teal",
        "approval.teal.map",
        "approval.bin",
        "clear.teal",
        "clear.teal.map",
        "clear.bin",
        "lsig.teal",
        "lsig.teal.map",
        "lsig.bin",
        "arc56.json",
    ] {
        let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.{suffix}")));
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

fn write_crate(
    dir_name: &str,
    package_name: &str,
    lib_rs: &str,
    metadata: Option<&str>,
) -> PathBuf {
    let root = workspace_root();
    let sdk_path = root.join("crates/puya-sdk");
    let crate_dir = root.join("target/test-fixtures/child-pipeline").join(dir_name);
    let src_dir = crate_dir.join("src");
    let _ = fs::remove_dir_all(&crate_dir);
    fs::create_dir_all(&src_dir).expect("create fixture crate src dir");
    let metadata_block = metadata.unwrap_or("");
    let cargo_toml = format!(
        r#"[package]
name = "{package_name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
puya-sdk = {{ path = "{}" }}

{metadata_block}
[workspace]
"#,
        sdk_path.display(),
    );
    fs::write(crate_dir.join("Cargo.toml"), cargo_toml).expect("write fixture Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write fixture src/lib.rs");
    crate_dir.join("Cargo.toml")
}

fn run_cargo_puya(
    target_dir: &Path,
    manifest_path: &Path,
    backend: &Path,
    out_dir: Option<&Path>,
) -> Output {
    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let mut cmd = Command::new(cargo_puya);
    cmd.env("CARGO_TARGET_DIR", target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(manifest_path)
        .arg("--backend")
        .arg(backend);
    if let Some(out_dir) = out_dir {
        cmd.arg("--out-dir").arg(out_dir);
    }
    cmd.output().expect("invoke cargo-puya")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn assert_success(output: &Output, label: &str) {
    assert!(
        output.status.success(),
        "{label} failed:\nstdout:\n{}\nstderr:\n{}",
        stdout_of(output),
        stderr_of(output)
    );
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0;
    for &b in bytes {
        h = (h * 131 + u64::from(b)) & 0xFFFF_FFFF;
    }
    h
}

const CHILD_TEMPLATE: &str = r#"#![no_std]
use puya_sdk::{clear, contract};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct Greeter;

#[contract]
impl Greeter {
    #[puya_sdk::method(readonly)]
    pub fn value(&self) -> u64 {
        __VALUE__
    }
}

#[clear]
pub fn clear_state() {}
"#;

fn child_source(value: u64) -> String {
    CHILD_TEMPLATE.replace("__VALUE__", &value.to_string())
}

fn parent_source(alias_env_component: &str, child_crate: &str) -> String {
    format!(
        r#"#![no_std]
use puya_sdk::contract;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {{
    loop {{}}
}}

const fn checksum(bytes: &[u8]) -> u64 {{
    let mut h: u64 = 0;
    let mut i = 0;
    while i < bytes.len() {{
        h = (h * 131 + bytes[i] as u64) & 0xFFFF_FFFF;
        i += 1;
    }}
    h
}}

const CHILD_APPROVAL: &[u8] =
    include_bytes!(concat!(env!("{alias_env_component}_DIR"), "/{child_crate}.approval.bin"));
const CHILD_CHECKSUM: u64 = checksum(CHILD_APPROVAL);

#[contract]
pub struct ParentFactory;

#[contract]
impl ParentFactory {{
    #[puya_sdk::method(readonly)]
    pub fn child_checksum(&self) -> u64 {{
        CHILD_CHECKSUM
    }}
}}
"#
    )
}

const EMPTY_CHILD_SOURCE: &str = r#"#![no_std]
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}

pub fn not_an_entry_point() -> u64 {
    7
}
"#;

const SIMPLE_CONTRACT_SOURCE: &str = r#"#![no_std]
use puya_sdk::contract;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct Dummy;

#[contract]
impl Dummy {
    #[puya_sdk::method(readonly)]
    pub fn value(&self) -> u64 {
        1
    }
}
"#;

#[test]
fn child_contract_artifact_pipeline() {
    let root = workspace_root();
    let target_dir = root.join("target/puya-child-pipeline-target");
    let profile_dir = target_dir.join("puya-unknown-unknown/release");
    let artifact_root = profile_dir.join("puya-children");

    // Use a private copy of the backend so the backend-change invalidation subcase can
    // update its mtime without disturbing other tests sharing the main backend dylib.
    let backend_copy_dir = root.join("target/test-out/child_artifacts_backend");
    fs::create_dir_all(&backend_copy_dir).expect("create backend copy dir");
    let backend_copy = backend_copy_dir.join(
        backend_path()
            .file_name()
            .expect("backend filename")
            .to_string_lossy()
            .to_string(),
    );
    fs::copy(backend_path(), &backend_copy).expect("copy backend dylib");

    // Invalidate only our fixture crates (keeping core/puya-sdk cached across runs).
    for crate_name in [
        "greeter_contract",
        "parent_contract",
        "missing_manifest_parent",
        "missing_artifact_parent",
        "no_entry_child",
        "cycle_a",
        "cycle_b",
    ] {
        invalidate_crate_cache(&target_dir, crate_name);
    }
    for alias in [
        "greeter",
        "empty_child",
        "cycle_b",
        "cycle_a",
    ] {
        let _ = fs::remove_dir_all(artifact_root.join(alias));
    }

    // 1. Parent declares child; child builds first and parent embeds its approval bytes.
    let _ = write_crate(
        "greeter_contract",
        "greeter_contract",
        &child_source(1),
        None,
    );
    let parent_dir = write_crate(
        "parent_contract",
        "parent_contract",
        &parent_source("PUYA_CHILD_GREETER", "greeter_contract"),
        Some("[package.metadata.puya.child_contracts]\ngreeter = \"../greeter_contract\"\n"),
    );
    let parent_out = root.join("target/test-out/child_pipeline_parent");
    let _ = fs::remove_dir_all(&parent_out);

    let output = run_cargo_puya(&target_dir, &parent_dir, &backend_copy, Some(&parent_out));
    assert_success(&output, "parent+child initial build");

    let greeter_artifact_dir = artifact_root.join("greeter");
    assert!(
        greeter_artifact_dir.is_dir(),
        "missing staged artifact dir: {}",
        greeter_artifact_dir.display()
    );
    for name in [
        "greeter_contract.approval.teal",
        "greeter_contract.approval.teal.map",
        "greeter_contract.approval.bin",
        "greeter_contract.clear.teal",
        "greeter_contract.clear.bin",
        "greeter_contract.arc56.json",
        "artifact.json",
        ".artifact.stamp",
    ] {
        assert!(
            greeter_artifact_dir.join(name).is_file(),
            "missing child artifact `{name}` in {}",
            greeter_artifact_dir.display()
        );
    }

    let approval_bin_path = greeter_artifact_dir.join("greeter_contract.approval.bin");
    let approval_bin = fs::read(&approval_bin_path).expect("read child approval.bin");
    assert!(!approval_bin.is_empty(), "child approval bytecode must not be empty");
    let clear_bin = fs::read(greeter_artifact_dir.join("greeter_contract.clear.bin"))
        .expect("read child clear.bin");
    assert!(!clear_bin.is_empty(), "child clear bytecode must not be empty");

    let artifact_json =
        fs::read_to_string(greeter_artifact_dir.join("artifact.json")).expect("read artifact.json");
    assert!(artifact_json.contains("\"schemaVersion\": 1"), "{artifact_json}");
    assert!(artifact_json.contains("\"alias\": \"greeter\""), "{artifact_json}");
    assert!(
        artifact_json.contains("\"crateName\": \"greeter_contract\""),
        "{artifact_json}"
    );
    assert!(
        artifact_json.contains("\"approvalProgram\": \"greeter_contract.approval.bin\""),
        "{artifact_json}"
    );
    assert!(
        artifact_json.contains("\"clearStateProgram\": \"greeter_contract.clear.bin\""),
        "{artifact_json}"
    );
    assert!(artifact_json.contains("\"contentHash\": \""), "{artifact_json}");

    let parent_teal = fs::read_to_string(parent_out.join("parent_contract.approval.teal"))
        .expect("read parent approval.teal");
    let expected_sum = checksum(&approval_bin);
    assert!(
        parent_teal.contains(&format!("0x151f7c7500000000{expected_sum:08x}")),
        "expected parent TEAL to embed child approval checksum {expected_sum}:\n{parent_teal}"
    );

    // 2. No-op rebuild stays cached (artifact dir untouched, neither crate recompiled).
    let cached = run_cargo_puya(&target_dir, &parent_dir, &backend_copy, Some(&parent_out));
    assert_success(&cached, "parent+child cached rebuild");
    let cached_err = stderr_of(&cached);
    assert!(
        !cached_err.contains("Compiling greeter_contract"),
        "unchanged child should remain cached:\n{cached_err}"
    );
    assert!(
        !cached_err.contains("Compiling parent_contract"),
        "unchanged parent should remain cached:\n{cached_err}"
    );
    assert!(
        !cached_err.contains("Compiling puya-sdk"),
        "unchanged backend stamp should keep puya-sdk cached:\n{cached_err}"
    );

    // 3. Child source change rebuilds child, updates artifact hash, and invalidates parent.
    thread::sleep(Duration::from_millis(50));
    let child_lib = root.join("target/test-fixtures/child-pipeline/greeter_contract/src/lib.rs");
    fs::write(&child_lib, child_source(2)).expect("update child source");
    let changed = run_cargo_puya(&target_dir, &parent_dir, &backend_copy, Some(&parent_out));
    assert_success(&changed, "parent+child after child source change");
    let changed_err = stderr_of(&changed);
    assert!(
        changed_err.contains("Compiling greeter_contract"),
        "expected child crate to recompile:\n{changed_err}"
    );
    assert!(
        changed_err.contains("Compiling parent_contract"),
        "expected parent crate to be invalidated when child artifact changed:\n{changed_err}"
    );

    let approval_bin_2 = fs::read(&approval_bin_path).expect("read updated child approval.bin");
    assert_ne!(approval_bin, approval_bin_2, "child bytecode should change");
    let artifact_json_2 =
        fs::read_to_string(greeter_artifact_dir.join("artifact.json")).expect("read artifact.json");
    assert_ne!(
        artifact_json, artifact_json_2,
        "child artifact content hash should change"
    );
    let parent_teal_2 = fs::read_to_string(parent_out.join("parent_contract.approval.teal"))
        .expect("read updated parent approval.teal");
    let expected_sum_2 = checksum(&approval_bin_2);
    assert_ne!(expected_sum, expected_sum_2);
    assert!(
        parent_teal_2.contains(&format!("0x151f7c7500000000{expected_sum_2:08x}")),
        "expected parent TEAL to embed new child approval checksum {expected_sum_2}:\n{parent_teal_2}"
    );

    // 4. Backend change invalidates caches (including child+parent) via backend stamp.
    thread::sleep(Duration::from_millis(50));
    fs::copy(backend_path(), &backend_copy).expect("refresh backend copy mtime");
    let backend_changed =
        run_cargo_puya(&target_dir, &parent_dir, &backend_copy, Some(&parent_out));
    assert_success(&backend_changed, "parent+child after backend change");
    let backend_err = stderr_of(&backend_changed);
    assert!(
        backend_err.contains("Compiling greeter_contract"),
        "expected child crate rebuild after backend change:\n{backend_err}"
    );
    assert!(
        backend_err.contains("Compiling parent_contract"),
        "expected parent crate rebuild after backend change:\n{backend_err}"
    );

    // 5. Missing child manifest is diagnosed with alias + expected path.
    let missing_parent_dir = write_crate(
        "missing_manifest_parent",
        "missing_manifest_parent",
        &parent_source("PUYA_CHILD_MISSING", "missing_child"),
        Some("[package.metadata.puya]\nchild_contracts = { missing = \"../does_not_exist\" }\n"),
    );
    let missing = run_cargo_puya(
        &target_dir,
        &missing_parent_dir,
        &backend_copy,
        None,
    );
    assert!(!missing.status.success(), "missing child manifest must fail");
    let missing_err = stderr_of(&missing);
    assert!(
        missing_err.contains("child contract `missing`")
            && missing_err.contains("has no Cargo.toml")
            && missing_err.contains("does_not_exist"),
        "expected actionable missing-manifest error, got:\n{missing_err}"
    );

    // 6. Child that compiles but emits no program artifact is diagnosed clearly.
    write_crate(
        "no_entry_child",
        "no_entry_child",
        EMPTY_CHILD_SOURCE,
        None,
    );
    let missing_artifact_parent_dir = write_crate(
        "missing_artifact_parent",
        "missing_artifact_parent",
        SIMPLE_CONTRACT_SOURCE,
        Some(
            "[package.metadata.puya.child_contracts]\nempty_child = \"../no_entry_child\"\n",
        ),
    );
    let missing_artifact = run_cargo_puya(
        &target_dir,
        &missing_artifact_parent_dir,
        &backend_copy,
        None,
    );
    assert!(
        !missing_artifact.status.success(),
        "child without compiled program artifact must fail"
    );
    let missing_artifact_err = stderr_of(&missing_artifact);
    assert!(
        missing_artifact_err.contains("child contract `empty_child`")
            && missing_artifact_err.contains("produced no compiled program artifact"),
        "expected actionable missing-artifact error, got:\n{missing_artifact_err}"
    );

    // 7. Dependency cycles are rejected with the full alias/path chain.
    write_crate(
        "cycle_a",
        "cycle_a",
        SIMPLE_CONTRACT_SOURCE,
        Some("[package.metadata.puya.child_contracts]\nb = \"../cycle_b\"\n"),
    );
    let _ = write_crate(
        "cycle_b",
        "cycle_b",
        SIMPLE_CONTRACT_SOURCE,
        Some("[package.metadata.puya.child_contracts]\na = \"../cycle_a\"\n"),
    );
    let cycle_a_manifest =
        root.join("target/test-fixtures/child-pipeline/cycle_a/Cargo.toml");
    let cycle = run_cargo_puya(&target_dir, &cycle_a_manifest, &backend_copy, None);
    assert!(!cycle.status.success(), "child dependency cycle must fail");
    let cycle_err = stderr_of(&cycle);
    assert!(
        cycle_err.contains("dependency cycle detected in child contracts")
            && cycle_err.contains("cycle_a")
            && cycle_err.contains("cycle_b")
            && cycle_err.contains("-> b:")
            && cycle_err.contains("-> a:"),
        "expected actionable cycle error with chain, got:\n{cycle_err}"
    );
}
