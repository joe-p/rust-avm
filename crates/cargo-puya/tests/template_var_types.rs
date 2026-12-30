//! Phase 3 integration coverage for typed template-variable capture.
//!
//! Compiles a fixture exercising every supported `TemplateVarType` plus ARC-4 and legacy raw
//! template variables, verifying lowering still emits the expected TEAL template placeholders
//! and ARC-56 templateVariables keys without changing AVM execution semantics.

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
    for suffix in [
        "approval.teal",
        "approval.teal.map",
        "approval.bin",
        "clear.teal",
        "clear.teal.map",
        "clear.bin",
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

fn run_python(root: &Path, args: &[String]) -> String {
    let output = Command::new("python3")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap_or_else(|err| {
            panic!(
                "failed to invoke `python3` for template-variable ARC-56 checks: {err}\n\
                 python3 is required to validate emitted ARC-56 artifacts; ensure it is installed and on PATH"
            )
        });
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "Python template-variable ARC-56 check failed with status {}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}",
        output.status
    );
    stdout.into_owned()
}

#[test]
fn typed_template_vars_compile_and_preserve_placeholders() {
    let root = workspace_root();
    let fixture_dir = root.join("target/test-fixtures/template_var_types");
    let _ = fs::remove_dir_all(&fixture_dir);
    fs::create_dir_all(fixture_dir.join("src")).expect("create fixture src");
    let lib_rs = fs::read_to_string(root.join("tests/fixtures/template_var_types.rs"))
        .expect("read fixture source");
    fs::write(fixture_dir.join("src/lib.rs"), lib_rs).expect("write fixture lib.rs");
    let cargo_toml = format!(
        r#"[package]
name = "template_var_types"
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
        root.join("crates/puya-sdk").display()
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write fixture Cargo.toml");

    let target_dir = root.join("target/puya-template-var-types-target");
    invalidate_crate_cache(&target_dir, "template_var_types");
    let out_dir = root.join("target/test-out/template_var_types");
    let _ = fs::remove_dir_all(&out_dir);

    let output = Command::new(env!("CARGO_BIN_EXE_cargo-puya"))
        .env("CARGO_TARGET_DIR", &target_dir)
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
        "template_var_types build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let approval_path = out_dir.join("template_var_types.approval.teal");
    let arc56_path = out_dir.join("template_var_types.arc56.json");
    let approval = fs::read_to_string(&approval_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", approval_path.display()));
    let arc56 = fs::read_to_string(&arc56_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", arc56_path.display()));

    for name in [
        "TMPL_CALLER",
        "TMPL_GREETING",
        "PRFX_GREETING",
        "TMPL_COUNT",
        "TMPL_FLAG",
        "TMPL_APP",
        "TMPL_ASSET",
        "TMPL_DIGEST",
        "TMPL_RAW",
        "TMPL_BIG",
        "TMPL_PAIR",
        "TMPL_TUPLE",
        "TMPL_LEGACY_INT",
        "TMPL_LEGACY_BYTES",
    ] {
        assert!(
            approval.contains(name),
            "approval TEAL missing template variable `{name}`:\n{approval}"
        );
    }

    assert!(arc56.contains("\"templateVariables\""), "missing templateVariables:\n{arc56}");
    for key in [
        "CALLER",
        "GREETING",
        "PRFX_GREETING",
        "COUNT",
        "FLAG",
        "APP",
        "ASSET",
        "DIGEST",
        "RAW",
        "BIG",
        "PAIR",
        "TUPLE",
        "LEGACY_INT",
        "LEGACY_BYTES",
    ] {
        assert!(
            arc56.contains(&format!("\"{key}\":")),
            "ARC-56 missing template variable key `{key}`:\n{arc56}"
        );
    }

    // Validate the emitted artifact directory with the shared ARC-56 stdlib validator.
    let validator_stdout = run_python(
        &root,
        &[
            root.join("tests/puya_parity/arc56_validate.py")
                .to_string_lossy()
                .into_owned(),
            "--emit-root".to_string(),
            out_dir.to_string_lossy().into_owned(),
        ],
    );
    assert!(
        validator_stdout.contains("ARC-56 validation passed"),
        "unexpected validator output:\n{validator_stdout}"
    );

    // Parse the JSON with Python's json module (robust to whitespace/formatting changes),
    // asserting the exact concrete ARC-56 types captured for each source template variable.
    let check_script = r#"
import json
import sys

with open(sys.argv[1], "r", encoding="utf-8") as f:
    doc = json.load(f)
expected = json.loads(sys.argv[2])
tv = doc["templateVariables"]
assert isinstance(tv, dict), tv
actual = {}
for name, entry in tv.items():
    assert isinstance(entry, dict), (name, entry)
    assert isinstance(entry.get("type"), str), (name, entry)
    actual[name] = entry["type"]
assert actual == expected, (
    "templateVariables type mismatch:\nexpected=" + json.dumps(expected, sort_keys=True)
    + "\nactual=" + json.dumps(actual, sort_keys=True)
)
"#;
    let expected_types = r#"{
  "CALLER": "address",
  "GREETING": "string",
  "PRFX_GREETING": "string",
  "COUNT": "uint64",
  "FLAG": "bool",
  "APP": "uint64",
  "ASSET": "uint64",
  "DIGEST": "byte[32]",
  "RAW": "AVMBytes",
  "BIG": "AVMBytes",
  "PAIR": "Pair",
  "TUPLE": "(uint64,uint64)",
  "LEGACY_INT": "AVMUint64",
  "LEGACY_BYTES": "AVMBytes"
}"#;
    let check_stdout = run_python(
        &root,
        &[
            "-c".to_string(),
            check_script.to_string(),
            arc56_path.to_string_lossy().into_owned(),
            expected_types.to_string(),
        ],
    );
    assert!(
        check_stdout.is_empty(),
        "unexpected Python template-variable check stdout:\n{check_stdout}"
    );
}
