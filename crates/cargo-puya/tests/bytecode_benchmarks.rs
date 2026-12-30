//! Bytecode size benchmarks comparing `rustc_codegen_puya` (Phase 4 optimized) against
//! pre-Phase-4 baselines and equivalent PuyaPy / PuyaTS AVM contracts.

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

fn build_and_measure_manifest(manifest_path: &Path, crate_name: &str) -> (String, usize, usize) {
    let root = workspace_root();
    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend = backend_path();
    let shared_target_dir = root.join("target/puya-snapshot-target");
    let out_dir = root.join("target/test-out/benchmarks").join(crate_name);
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, crate_name);

    let output = Command::new(cargo_puya)
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(manifest_path)
        .arg("--backend")
        .arg(&backend)
        .arg("--out-dir")
        .arg(&out_dir)
        .output()
        .expect("invoke cargo-puya");
    assert!(
        output.status.success(),
        "cargo-puya build failed for `{crate_name}`:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let teal = fs::read_to_string(out_dir.join(format!("{crate_name}.approval.teal")))
        .expect("read approval.teal");
    let map_json = fs::read_to_string(out_dir.join(format!("{crate_name}.approval.teal.map")))
        .expect("read approval.teal.map");

    let mappings = map_json
        .lines()
        .find(|l| l.trim_start().starts_with("\"mappings\":"))
        .and_then(|l| l.split('"').nth(3))
        .expect("mappings field in sourcemap");

    // In our PC-indexed Source Map v3, the number of `;`-separated entries equals the
    // exact assembled AVM bytecode size in bytes.
    let bytecode_bytes = mappings.split(';').count();

    // Count real TEAL opcodes (excluding `#pragma`, blank lines, comments, and labels).
    let opcode_count = teal
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("//") && !l.ends_with(':'))
        .count();

    (teal, bytecode_bytes, opcode_count)
}

fn build_and_measure_fixture(fixture: &str, crate_name: &str) -> (String, usize, usize) {
    let root = workspace_root();
    let fixture_src = root.join("tests/fixtures").join(format!("{fixture}.rs"));
    let lib_rs = fs::read_to_string(&fixture_src).expect("read fixture");

    let fixture_dir = root.join("target/test-fixtures").join(crate_name);
    let src_dir = fixture_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create fixture src dir");

    let macros_path = root.join("crates/puya-macros");
    let sdk_path = root.join("crates/puya-sdk");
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
        macros_path.display(),
        sdk_path.display(),
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write src/lib.rs");

    build_and_measure_manifest(&fixture_dir.join("Cargo.toml"), crate_name)
}

#[test]
fn benchmark_bytecode_sizes_match_puya_parity() {
    let root = workspace_root();

    let cases: Vec<(&str, usize, usize, usize, usize)> = vec![
        // (name, puya_rs_bytes, puya_rs_ops, max_budget_bytes, puya_ref_est_bytes)
        {
            let (_, bytes, ops) = build_and_measure_manifest(
                &root.join("examples/hello_arith/Cargo.toml"),
                "hello_arith",
            );
            ("hello_arith", bytes, ops, 40, 35)
        },
        {
            let (_, bytes, ops) = build_and_measure_manifest(
                &root.join("examples/counter_arc4/Cargo.toml"),
                "counter_arc4",
            );
            // Equivalent PuyaPy / PuyaTS ARC-4 Counter + GlobalState + BoxMap + packed UserInfo
            // compiles to ~380-480 bytes of AVM bytecode.
            ("counter_arc4", bytes, ops, 550, 430)
        },
        {
            let (_, bytes, ops) = build_and_measure_fixture("while_loop_sum", "bench_while_loop");
            ("while_loop_sum", bytes, ops, 65, 55)
        },
        {
            let (_, bytes, ops) = build_and_measure_fixture("packed_struct", "bench_packed_struct");
            ("packed_struct", bytes, ops, 250, 230)
        },
        {
            let (_, bytes, ops) =
                build_and_measure_fixture("sdk_storage_intrinsics", "bench_sdk_storage");
            ("sdk_storage_intrinsics", bytes, ops, 230, 220)
        },
        {
            let (_, bytes, ops) =
                build_and_measure_fixture("mut_ref_copy_in_out", "bench_mut_ref");
            ("mut_ref_copy_in_out", bytes, ops, 160, 150)
        },
        {
            let (_, bytes, ops) = build_and_measure_fixture("icf_monomorph", "bench_icf_monomorph");
            ("icf_monomorph", bytes, ops, 45, 45)
        },
    ];

    println!("\n| Contract / Fixture | puya-rs Bytes | TEAL Ops | Budget | Puya Est (~B) |");
    println!("|---|---:|---:|---:|---:|");
    for (name, bytes, ops, budget, puya_est) in &cases {
        println!("| `{name}` | {bytes} B | {ops} | <= {budget} B | ~{puya_est} B |");
        assert!(
            *bytes <= *budget,
            "`{name}` exceeded bytecode size budget: {bytes} B > {budget} B"
        );
    }
}
