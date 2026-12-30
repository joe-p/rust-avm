//! Phase 5 ARC-56 conformance integration coverage for Rust-keyword field names.
//!
//! Compiles `tests/fixtures/keyword_field_names.rs` and validates the emitted ARC-56 JSON both
//! with the shared standard-library validator and targeted JSON-aware assertions covering raw
//! identifier field names (`type`, `ref`, `match`), expanded struct method signatures, event
//! fields, storage keys, and canonical ARC-4/ARC-28 selectors in the emitted TEAL.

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
                "failed to invoke `python3` for ARC-56 conformance checks: {err}\n\
                 python3 is required to validate emitted ARC-56 artifacts; ensure it is installed and on PATH"
            )
        });
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "Python ARC-56 conformance check failed with status {}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}",
        output.status
    );
    stdout.into_owned()
}

#[test]
fn keyword_field_names_produce_conformant_arc56() {
    const CRATE_NAME: &str = "keyword_field_names";
    let root = workspace_root();
    let fixture_dir = root.join("target/test-fixtures").join(CRATE_NAME);
    let _ = fs::remove_dir_all(&fixture_dir);
    fs::create_dir_all(fixture_dir.join("src")).expect("create fixture src");
    let lib_rs = fs::read_to_string(root.join("tests/fixtures/keyword_field_names.rs"))
        .expect("read keyword_field_names fixture source");
    fs::write(fixture_dir.join("src/lib.rs"), lib_rs).expect("write fixture lib.rs");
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
        root.join("crates/puya-macros").display(),
        root.join("crates/puya-sdk").display()
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write fixture Cargo.toml");

    let target_dir = root.join("target/puya-keyword-field-names-target");
    invalidate_crate_cache(&target_dir, CRATE_NAME);
    let out_dir = root.join("target/test-out").join(CRATE_NAME);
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
        "keyword_field_names build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let arc56_path = out_dir.join(format!("{CRATE_NAME}.arc56.json"));
    let approval_path = out_dir.join(format!("{CRATE_NAME}.approval.teal"));
    let arc56 = fs::read_to_string(&arc56_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", arc56_path.display()));
    let approval = fs::read_to_string(&approval_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", approval_path.display()));

    // Run the shared stdlib validator over the emitted artifact directory.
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

    // Targeted JSON-aware checks (Python json parser, so field order/whitespace never matters;
    // struct/event field order itself is compared because ARC-4 selectors depend on it).
    let check_script = r#"
import json
import sys

with open(sys.argv[1], "r", encoding="utf-8") as f:
    doc = json.load(f)

methods = {m["name"]: m for m in doc["methods"]}
expected_struct_type = "(uint8,uint8,bool,string,uint64)"

bump = methods["bump"]
assert len(bump["args"]) == 1, bump["args"]
bump_arg = bump["args"][0]
assert bump_arg["name"] == "value", bump_arg
assert bump_arg["type"] == expected_struct_type, bump_arg
assert bump_arg.get("struct") == "KeywordFields", bump_arg
bump_ret = bump["returns"]
assert bump_ret["type"] == expected_struct_type, bump_ret
assert bump_ret.get("struct") == "KeywordFields", bump_ret

set_type = methods["set_type"]
assert len(set_type["args"]) == 1, set_type["args"]
assert set_type["args"][0]["name"] == "type", set_type["args"]
assert set_type["args"][0]["type"] == "uint8", set_type["args"]

expected_struct_fields = [
    ("type", "uint8"),
    ("ref", "uint8"),
    ("match", "bool"),
    ("label", "string"),
    ("value", "uint64"),
]
actual_struct_fields = [
    (field["name"], field["type"]) for field in doc["structs"]["KeywordFields"]
]
assert actual_struct_fields == expected_struct_fields, actual_struct_fields

# Packed keyword structs are only emitted when reachable in ARC-56 `structs`; if present,
# their field names must also preserve Rust keywords and expanded primitive types.
packed_fields = doc["structs"].get("PackedKeyword")
if packed_fields is not None:
    actual_packed = [(field["name"], field["type"]) for field in packed_fields]
    assert actual_packed == [("type", "uint8"), ("value", "uint64")], actual_packed

expected_event_args = [
    {"name": "type", "type": "uint8"},
    {"name": "amount", "type": "uint64"},
]
top_event = next(e for e in doc["events"] if e["name"] == "KeywordEvent")
assert top_event["args"] == expected_event_args, top_event["args"]
method_event = next(
    e for e in methods["emit_keyword"]["events"] if e["name"] == "KeywordEvent"
)
assert method_event["args"] == expected_event_args, method_event["args"]

global_keys = doc["state"]["keys"]["global"]
assert global_keys["type"]["key"] == "dHlwZQ==", global_keys["type"]
assert global_keys["type"]["keyType"] == "AVMString", global_keys["type"]
assert global_keys["ref"]["key"] == "cmVm", global_keys["ref"]
assert global_keys["ref"]["keyType"] == "AVMString", global_keys["ref"]
"#;
    let check_stdout = run_python(
        &root,
        &[
            "-c".to_string(),
            check_script.to_string(),
            arc56_path.to_string_lossy().into_owned(),
        ],
    );
    assert!(check_stdout.is_empty(), "unexpected Python check stdout:\n{check_stdout}");

    // Selector `0xf498cb1d` is the ARC-4 method selector for
    // `bump((uint8,uint8,bool,string,uint64))(uint8,uint8,bool,string,uint64)`: the expanded
    // canonical field list preserves keyword field names/order rather than Rust's `type_`
    // spelling. Selector `0x06382b8a` is the ARC-28 event selector for
    // `KeywordEvent(uint8,uint64)` (canonical field `type`, then `amount`).
    // These are SHA-512/256 first-4-byte selectors, so they also guard the canonical
    // expansion/order used by ARC-4 encoding independently of JSON formatting.
    assert!(
        approval.contains("0xf498cb1d"),
        "approval TEAL missing ARC-4 bump selector 0xf498cb1d:\n{approval}"
    );
    assert!(
        approval.contains("0x06382b8a"),
        "approval TEAL missing ARC-28 KeywordEvent selector 0x06382b8a:\n{approval}"
    );

    // Keep the raw JSON string checked as a valid document too (guards against accidental
    // truncation or partial writes before the JSON-aware assertions above).
    assert!(arc56.trim_start().starts_with('{') && arc56.trim_end().ends_with('}'));
}
