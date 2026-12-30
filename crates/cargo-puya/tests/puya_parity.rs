//! Automated Puya feature, example & regression parity test harness (`tests/puya_parity/`).
//!
//! Reads `tests/puya_parity/manifest.tsv`, compiles every Rust parity contract using a
//! shared `CARGO_TARGET_DIR` (`target/puya-parity-target`) so `core`, `compiler_builtins`,
//! and `puya-sdk` compile once, validates emitted TEAL structure and required opcodes, and
//! writes compiled artifacts to `target/test-out/puya_parity/<id>/` for `compare.py` and
//! `algod` LocalNet verification.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
struct ParityCase {
    id: String,
    category: String,
    rust_path: String,
    puya_approval: Option<String>,
    puya_clear: Option<String>,
    required_ops: Vec<String>,
}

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

fn parse_manifest(root: &Path) -> Vec<ParityCase> {
    let path = root.join("tests/puya_parity/manifest.tsv");
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let mut cases = Vec::new();
    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        assert_eq!(
            cols.len(),
            6,
            "manifest.tsv line {} expected 6 tab-separated columns, got {}: {line}",
            line_no + 1,
            cols.len()
        );
        let opt = |s: &str| {
            let t = s.trim();
            if t.is_empty() || t == "-" {
                None
            } else {
                Some(t.to_string())
            }
        };
        let required_ops = match opt(cols[5]) {
            Some(list) => list
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect(),
            None => Vec::new(),
        };
        cases.push(ParityCase {
            id: cols[0].trim().to_string(),
            category: cols[1].trim().to_string(),
            rust_path: cols[2].trim().to_string(),
            puya_approval: opt(cols[3]),
            puya_clear: opt(cols[4]),
            required_ops,
        });
    }
    cases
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

/// If `librustc_codegen_puya.so` changed since the last parity run, invalidate `puya-sdk`
/// inside `target_dir` so cross-crate MIR/rlibs match the updated backend (keeping `core`
/// cached) and report that callers must also invalidate cached contract crates.
fn sync_backend_stamp(target_dir: &Path, backend: &Path) -> bool {
    let mtime = fs::metadata(backend)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| format!("{}:{}", d.as_secs(), d.subsec_nanos()))
        .unwrap_or_default();
    let stamp_path = target_dir.join(".backend_mtime");
    let prev = fs::read_to_string(&stamp_path).unwrap_or_default();
    if prev != mtime {
        invalidate_crate_cache(target_dir, "puya_sdk");
        invalidate_crate_cache(target_dir, "puya-sdk");
        let _ = fs::create_dir_all(target_dir);
        let _ = fs::write(&stamp_path, mtime);
        true
    } else {
        false
    }
}

struct StagedCase<'a> {
    case: &'a ParityCase,
    manifest_path: PathBuf,
    crate_name: String,
    /// True for multi-file crates with child contracts that must be built standalone with
    /// their own `[workspace]` manifest instead of as a member of the shared parity
    /// workspace.
    in_place: bool,
    /// Relative path of this crate's directory inside `target/puya-parity-workspace`.
    workspace_member: Option<String>,
}

fn write_if_changed(path: &Path, contents: &str) {
    if fs::read_to_string(path).ok().as_deref() != Some(contents) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create staged parent dir");
        }
        fs::write(path, contents).expect("write staged file");
    }
}

fn copy_file_if_changed(src: &Path, dst: &Path) {
    let bytes = fs::read(src).unwrap_or_else(|e| panic!("failed to read {}: {e}", src.display()));
    if fs::read(dst).ok().as_deref() != Some(bytes.as_slice()) {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).expect("create staged parent dir");
        }
        fs::write(dst, bytes).unwrap_or_else(|e| panic!("failed to write {}: {e}", dst.display()));
    }
}

/// Recursively copies a crate's sources into the staged workspace, skipping Cargo
/// manifests/lockfiles (the caller generates those).
fn copy_crate_sources(src_dir: &Path, dst_dir: &Path) {
    let entries = fs::read_dir(src_dir)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", src_dir.display()));
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name == "Cargo.toml" || name == "Cargo.lock" || name == "target" {
            continue;
        }
        let dest = dst_dir.join(&name);
        if path.is_dir() {
            copy_crate_sources(&path, &dest);
        } else {
            copy_file_if_changed(&path, &dest);
        }
    }
}

fn staged_cargo_toml(root: &Path, crate_name: &str) -> String {
    let macros_path = root.join("crates/puya-macros");
    let sdk_path = root.join("crates/puya-sdk");
    // No `[workspace]` table here: staged crates are members of the generated
    // `target/puya-parity-workspace` so Cargo compiles them all in parallel.
    format!(
        r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
puya-macros = {{ path = "{}" }}
puya-sdk = {{ path = "{}" }}
"#,
        macros_path.display(),
        sdk_path.display(),
    )
}

fn stage_case<'a>(root: &Path, case: &'a ParityCase) -> StagedCase<'a> {
    let src_path = root.join("tests/puya_parity").join(&case.rust_path);
    assert!(
        src_path.exists(),
        "parity contract source missing: {}",
        src_path.display()
    );

    // Multi-file crate with its own Cargo.toml: crates declaring child contracts must
    // still be built standalone (the workspace-only cargo-puya path does not stage child
    // artifacts); all other multi-file crates are copied into the shared workspace so
    // Cargo can build them in parallel with the single-file fixtures.
    if src_path.file_name().and_then(|n| n.to_str()) == Some("Cargo.toml") {
        let manifest_text = fs::read_to_string(&src_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", src_path.display()));
        if manifest_text.contains("child_contracts") {
            return StagedCase {
                case,
                manifest_path: src_path,
                crate_name: case.id.clone(),
                in_place: true,
                workspace_member: None,
            };
        }

        let crate_src_dir = src_path.parent().expect("crate manifest parent");
        let rel_crate_dir = crate_src_dir
            .strip_prefix(root.join("tests/puya_parity"))
            .expect("multi-file parity crate under tests/puya_parity");
        let staged_crate_dir = root
            .join("target/puya-parity-workspace/crates")
            .join(rel_crate_dir);
        copy_crate_sources(crate_src_dir, &staged_crate_dir);
        // Copy group-level shared Rust modules referenced via `#[path = "../../common.rs"]`.
        if let Some(group_src_dir) = crate_src_dir.parent()
            && let Ok(entries) = fs::read_dir(group_src_dir)
        {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("rs") {
                    let dest = staged_crate_dir
                        .parent()
                        .expect("staged crate parent")
                        .join(entry.file_name());
                    copy_file_if_changed(&path, &dest);
                }
            }
        }
        let manifest_path = staged_crate_dir.join("Cargo.toml");
        let cargo_toml = staged_cargo_toml(root, &case.id);
        write_if_changed(&manifest_path, &cargo_toml);
        let workspace_member = format!("crates/{}", rel_crate_dir.display());
        return StagedCase {
            case,
            manifest_path,
            crate_name: case.id.clone(),
            in_place: false,
            workspace_member: Some(workspace_member),
        };
    }

    // Single-file `.rs` fixture: stage into
    // `target/puya-parity-workspace/crates/<id>/` (inside the generated workspace
    // root so Cargo does not attribute it to the repository workspace).
    let lib_rs = fs::read_to_string(&src_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", src_path.display()));
    let crate_dir = root
        .join("target/puya-parity-workspace/crates")
        .join(&case.id);
    let src_dir = crate_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create parity crate src dir");

    let cargo_toml = staged_cargo_toml(root, &case.id);
    let manifest_path = crate_dir.join("Cargo.toml");
    // Only rewrite if changed to avoid needless Cargo fingerprinting churn.
    write_if_changed(&manifest_path, &cargo_toml);
    write_if_changed(&src_dir.join("lib.rs"), &lib_rs);

    StagedCase {
        case,
        manifest_path,
        crate_name: case.id.clone(),
        in_place: false,
        workspace_member: Some(format!("crates/{}", case.id)),
    }
}

fn copy_crate_artifacts(target_dir: &Path, crate_name: &str, out_dir: &Path) {
    fs::create_dir_all(out_dir).expect("create parity out dir");
    let profile_dir = target_dir.join("puya-unknown-unknown/release");
    let crate_build_dir = profile_dir.join("build").join(crate_name);
    let prefix = format!("{crate_name}.");
    let mut found = Vec::new();
    find_crate_artifacts(&crate_build_dir, &prefix, &mut found);
    for src in found {
        if let Some(name) = src.file_name() {
            let dest = out_dir.join(name);
            fs::copy(&src, &dest).unwrap_or_else(|e| {
                panic!(
                    "failed to copy {} to {}: {e}",
                    src.display(),
                    dest.display()
                )
            });
        }
    }
}

fn find_crate_artifacts(dir: &Path, prefix: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            find_crate_artifacts(&path, prefix, out);
        } else if let Some(name) = path.file_name().and_then(|s| s.to_str())
            && name.starts_with(prefix)
            && (name.ends_with(".approval.teal")
                || name.ends_with(".approval.teal.map")
                || name.ends_with(".clear.teal")
                || name.ends_with(".clear.teal.map")
                || name.ends_with(".lsig.teal")
                || name.ends_with(".lsig.teal.map")
                || name.ends_with(".arc56.json"))
        {
            out.push(path);
        }
    }
}

fn write_parity_workspace(root: &Path, members: &[&StagedCase]) -> PathBuf {
    let ws_dir = root.join("target/puya-parity-workspace");
    fs::create_dir_all(&ws_dir).expect("create parity workspace dir");
    let mut manifest = String::from("[workspace]\nresolver = \"2\"\nmembers = [\n");
    for staged in members {
        manifest.push_str(&format!(
            "    \"{}\",\n",
            staged
                .workspace_member
                .as_deref()
                .expect("workspace member path for non-in-place case")
        ));
    }
    manifest.push_str("]\n");
    let manifest_path = ws_dir.join("Cargo.toml");
    if fs::read_to_string(&manifest_path).ok().as_deref() != Some(manifest.as_str()) {
        fs::write(&manifest_path, manifest).expect("write parity workspace Cargo.toml");
    }
    manifest_path
}

/// Extracts top-level contract event names from a generated ARC-56 JSON string.
fn top_level_event_names(arc56: &str) -> Vec<String> {
    let mut lines = arc56.lines();
    let Some(first) = lines.find(|line| line.starts_with("  \"events\":")) else {
        return Vec::new();
    };
    if first.contains("[]") {
        return Vec::new();
    }
    let mut names = Vec::new();
    for line in lines {
        if line == "  ]" || line == "  ]," {
            break;
        }
        if let Some(rest) = line.strip_prefix("      \"name\": \"")
            && let Some(end) = rest.find('"')
        {
            names.push(rest[..end].to_string());
        }
    }
    names
}

fn count_teal_ops(teal: &str) -> usize {
    teal.lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty() && !l.starts_with('#') && !l.starts_with("//") && !l.ends_with(':')
        })
        .count()
}

fn bytecode_bytes_from_map(map_json: &str) -> usize {
    let mappings = map_json
        .lines()
        .find(|l| l.trim_start().starts_with("\"mappings\":"))
        .and_then(|l| l.split('"').nth(3))
        .expect("mappings field in sourcemap");
    mappings.split(';').count()
}

fn run_python_artifact_check(root: &Path, script_rel: &str, extra_args: &[String]) -> String {
    let script = root.join(script_rel);
    assert!(
        script.exists(),
        "expected Python artifact check script at {}",
        script.display()
    );
    let output = Command::new("python3")
        .current_dir(root)
        .arg(&script)
        .args(extra_args)
        .output()
        .unwrap_or_else(|err| {
            panic!(
                "failed to invoke `python3 {}`: {err}\n\
                 python3 is required to validate emitted ARC-56 artifacts; ensure it is installed and on PATH",
                script.display()
            )
        });
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "`{}` failed with status {}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}",
        script.display(),
        output.status
    );
    stdout.into_owned()
}

#[test]
fn compile_and_verify_all_puya_parity_contracts() {
    let root = workspace_root();
    let cases = parse_manifest(&root);
    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend = backend_path();
    let shared_target_dir = root.join("target/puya-parity-target");
    let backend_changed = sync_backend_stamp(&shared_target_dir, &backend);

    let filter = std::env::var("PUYA_PARITY_FILTER").ok();
    let mut total_compiled = 0usize;
    let mut total_rust_bytes = 0usize;
    let mut total_rust_ops = 0usize;
    let mut failures: Vec<String> = Vec::new();

    let selected: Vec<StagedCase> = cases
        .iter()
        .filter(|case| match &filter {
            Some(f) => {
                case.id.contains(f.as_str())
                    || case.category.contains(f.as_str())
                    || case.rust_path.contains(f.as_str())
            }
            None => true,
        })
        .map(|case| stage_case(&root, case))
        .collect();

    for staged in &selected {
        let out_dir = root
            .join("target/test-out/puya_parity")
            .join(&staged.case.id);
        let _ = fs::remove_dir_all(&out_dir);
        // Cargo fingerprints source changes itself, but not changes to the codegen
        // backend `.so`, so only force-rebuild every contract when the backend changed.
        if backend_changed {
            invalidate_crate_cache(&shared_target_dir, &staged.crate_name);
        }
    }

    // Single-file fixtures compile as one generated Cargo workspace so Cargo can build
    // all of them in parallel (sharing the cached `core` / `puya-sdk` artifacts).
    let workspace_members: Vec<&StagedCase> = selected.iter().filter(|s| !s.in_place).collect();
    let mut build_failures: Vec<(String, String)> = Vec::new();
    let mut global_build_stderr = String::new();
    if !workspace_members.is_empty() {
        let workspace_manifest = write_parity_workspace(&root, &workspace_members);
        let output = Command::new(cargo_puya)
            .env("CARGO_TARGET_DIR", &shared_target_dir)
            .args(["build", "--offline", "--manifest-path"])
            .arg(&workspace_manifest)
            .arg("--backend")
            .arg(&backend)
            .args(["--", "--keep-going"])
            .output()
            .expect("invoke cargo-puya");
        if !output.status.success() {
            global_build_stderr = format!(
                "stdout:\n{}\nstderr:\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            );
        }
    }

    // Multi-file crates with their own workspace manifest still compile one-by-one.
    for staged in selected.iter().filter(|s| s.in_place) {
        let output = Command::new(cargo_puya)
            .env("CARGO_TARGET_DIR", &shared_target_dir)
            .args(["build", "--offline", "--manifest-path"])
            .arg(&staged.manifest_path)
            .arg("--backend")
            .arg(&backend)
            .output()
            .expect("invoke cargo-puya");
        if !output.status.success() {
            build_failures.push((
                staged.case.id.clone(),
                format!(
                    "stdout:\n{}\nstderr:\n{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr),
                ),
            ));
        }
    }

    for staged in &selected {
        let case = staged.case;
        let crate_name = &staged.crate_name;
        let out_dir = root.join("target/test-out/puya_parity").join(&case.id);
        copy_crate_artifacts(&shared_target_dir, crate_name, &out_dir);

        let approval_path = out_dir.join(format!("{crate_name}.approval.teal"));
        let lsig_path = out_dir.join(format!("{crate_name}.lsig.teal"));
        if !approval_path.exists() && !lsig_path.exists() {
            let detail = build_failures
                .iter()
                .find(|(id, _)| id == &case.id)
                .map(|(_, msg)| msg.as_str())
                .unwrap_or(&global_build_stderr);
            failures.push(format!(
                "cargo-puya build failed for `{}` ({}):\n{detail}",
                case.id, case.rust_path,
            ));
            continue;
        }

        let lsig_path = out_dir.join(format!("{crate_name}.lsig.teal"));
        let (program_path, map_path) = if approval_path.exists() {
            (
                approval_path,
                out_dir.join(format!("{crate_name}.approval.teal.map")),
            )
        } else {
            (
                lsig_path,
                out_dir.join(format!("{crate_name}.lsig.teal.map")),
            )
        };
        let approval = fs::read_to_string(&program_path).unwrap_or_else(|e| {
            panic!(
                "missing compiled TEAL for `{}` at {}: {e}",
                case.id,
                program_path.display()
            )
        });
        let approval_map = fs::read_to_string(&map_path).unwrap_or_else(|e| {
            panic!(
                "missing compiled sourcemap for `{}` at {}: {e}",
                case.id,
                map_path.display()
            )
        });

        assert!(
            approval.starts_with("#pragma version 11\n")
                || approval.starts_with("#pragma version 12\n")
                || approval.starts_with("#pragma version 13\n"),
            "case `{}` approval TEAL missing valid #pragma version:\n{approval}",
            case.id
        );

        for req in &case.required_ops {
            if !approval.contains(req.as_str()) {
                failures.push(format!(
                    "case `{}` ({}) missing expected TEAL op/pattern `{req}`:\n{approval}",
                    case.id, case.category,
                ));
            }
        }

        if let Some(puya_rel) = &case.puya_approval {
            let puya_file = root.join("tests/references/puya").join(puya_rel);
            assert!(
                puya_file.exists(),
                "manifest entry `{}` references missing Puya approval TEAL: {}",
                case.id,
                puya_file.display()
            );
        }
        if let Some(puya_rel) = &case.puya_clear {
            let puya_file = root.join("tests/references/puya").join(puya_rel);
            assert!(
                puya_file.exists(),
                "manifest entry `{}` references missing Puya clear TEAL: {}",
                case.id,
                puya_file.display()
            );
        }

        total_rust_bytes += bytecode_bytes_from_map(&approval_map);
        total_rust_ops += count_teal_ops(&approval);
        total_compiled += 1;

        // Verify cross-module ARC-56 struct disambiguation and Phase C ARC-56 metadata.
        let check_arc56 = |case_id: &str, required: &[&str], failures: &mut Vec<String>| {
            let arc56_path = out_dir.join(format!("{crate_name}.arc56.json"));
            let arc56 = fs::read_to_string(&arc56_path)
                .unwrap_or_else(|e| panic!("missing {case_id} arc56.json: {e}"));
            for pat in required {
                if !arc56.contains(pat) {
                    failures.push(format!(
                        "case `{case_id}` ARC-56 JSON missing expected `{pat}`:\n{arc56}"
                    ));
                }
            }
        };
        let check_arc56_events = |case_id: &str, expected: &[&str], failures: &mut Vec<String>| {
            let arc56_path = out_dir.join(format!("{crate_name}.arc56.json"));
            let arc56 = fs::read_to_string(&arc56_path)
                .unwrap_or_else(|e| panic!("missing {case_id} arc56.json: {e}"));
            let actual = top_level_event_names(&arc56);
            let expected: Vec<String> = expected.iter().map(|name| (*name).to_string()).collect();
            if actual != expected {
                failures.push(format!(
                    "case `{case_id}` ARC-56 contract events mismatch: expected {expected:?}, got {actual:?}:\n{arc56}"
                ));
            }
        };
        match case.id.as_str() {
            "tuples_struct_by_name" => check_arc56(
                &case.id,
                &["\"StructOne\":", "\"StructTwo\":", "sub::StructTwo"],
                &mut failures,
            ),
            "examples_arc_28" => {
                check_arc56(
                    &case.id,
                    &[
                        "\"events\": [",
                        "\"name\": \"Swapped\"",
                        "\"name\": \"NativeSwapped\"",
                        "\"ufixed256x16\"",
                        "\"ufixed64x2\"",
                    ],
                    &mut failures,
                );
                check_arc56_events(&case.id, &["Swapped", "NativeSwapped"], &mut failures);
            }
            "devportal_events" => {
                check_arc56_events(&case.id, &["Swapped", "NativeStruct"], &mut failures);
            }
            "devportal_abimethod_options" => check_arc56(
                &case.id,
                &[
                    "\"name\": \"ping\"",
                    "\"readonly\": true",
                    "\"defaultValue\": { \"source\": \"global\", \"data\": \"fee_asset\" }",
                    "\"defaultValue\": { \"source\": \"method\", \"data\": \"get_join_event_count\" }",
                    "\"type\": \"asset\"",
                    "\"type\": \"application\"",
                    "\"type\": \"account\"",
                ],
                &mut failures,
            ),
            "devportal_contract_options_name" => check_arc56(
                &case.id,
                &["\"name\": \"OnChainName\"", "\"name\": \"hello\""],
                &mut failures,
            ),
            "devportal_contract_options_state" => check_arc56(
                &case.id,
                &[
                    "\"global\": { \"ints\": 16, \"bytes\": 8 }",
                    "\"local\": { \"ints\": 4, \"bytes\": 0 }",
                ],
                &mut failures,
            ),
            "devportal_contract_options_scratch" => check_arc56(
                &case.id,
                &["\"scratchVariables\":", "200..256"],
                &mut failures,
            ),
            "arc_56" => check_arc56(
                &case.id,
                &[
                    "\"SharedStruct\":",
                    "\"TopLevelStruct\":",
                    "\"StateStruct\":",
                    "\"EventOnly\":",
                    "\"name\": \"emits_error\"",
                    "\"events\": [",
                    "\"defaultValue\": { \"source\": \"literal\"",
                    "\"bareActions\": { \"create\": [\"NoOp\", \"OptIn\", \"DeleteApplication\"], \"call\": [\"NoOp\", \"OptIn\"] }",
                ],
                &mut failures,
            ),
            "storage_state_totals" => check_arc56(
                &case.id,
                &[
                    "\"global\": { \"ints\": 3, \"bytes\": 1 }",
                    "\"local\": { \"ints\": 1, \"bytes\": 1 }",
                ],
                &mut failures,
            ),
            "storage_global_map_account_struct" => check_arc56(
                &case.id,
                &[
                    "\"global\": { \"ints\": 0, \"bytes\": 10 }",
                    "\"maps\": {",
                    "\"map\": { \"prefix\": \"bWFw\", \"keyType\": \"address\", \"valueType\": \"Data\" }",
                ],
                &mut failures,
            ),
            "storage_local_map_uint64" => check_arc56(
                &case.id,
                &[
                    "\"local\": { \"ints\": 10, \"bytes\": 0 }",
                    "\"map\": { \"prefix\": \"bWFw\", \"keyType\": \"uint64\", \"valueType\": \"AVMUint64\" }",
                ],
                &mut failures,
            ),
            "reg_itxn_box_optimization_barrier" => {
                let box_get_count = approval.lines().filter(|l| l.trim() == "box_get").count();
                if box_get_count < 3 {
                    failures.push(format!(
                        "case `{}` expected >= 3 box_get ops across itxn_submit & app_box_put barriers, got {box_get_count}:\n{approval}",
                        case.id
                    ));
                }
            }
            "reg_box_read_cache" => {
                let box_get_count = approval.lines().filter(|l| l.trim() == "box_get").count();
                if box_get_count < 2 {
                    failures.push(format!(
                        "case `{}` expected >= 2 box_get ops across box_create barrier, got {box_get_count}:\n{approval}",
                        case.id
                    ));
                }
            }
            "deploy_template_variables" => check_arc56(
                &case.id,
                &[
                    "\"templateVariables\":",
                    "\"SOME_BYTES\":",
                    "\"UPDATABLE\":",
                    "\"DELETABLE\":",
                ],
                &mut failures,
            ),
            "comp_everything" => check_arc56(
                &case.id,
                &[
                    "\"name\": \"MyContract\"",
                    "\"name\": \"register\"",
                    "\"name\": \"say_hello\"",
                    "\"name\": \"calculate\"",
                    "\"name\": \"close_out\"",
                ],
                &mut failures,
            ),
            "xgov_council" | "xgov_registry_mock" | "xgov_subscriber_app_mock" => {
                check_arc56_events(&case.id, &[], &mut failures);
            }
            "xgov_proposal" => check_arc56_events(
                &case.id,
                &["Opened", "Submitted", "Vote", "Scrutiny", "Review"],
                &mut failures,
            ),
            "xgov_registry" => check_arc56_events(
                &case.id,
                &[
                    "XGovSubscribed",
                    "XGovUnsubscribed",
                    "ProposerSubscribed",
                    "ProposerKYC",
                    "NewCommittee",
                    "NewProposal",
                ],
                &mut failures,
            ),
            "reg_itxn_aliasing_fields" => {
                let pos_type = approval.find("itxn_field Type\n");
                let pos_type_enum = approval.find("itxn_field TypeEnum\n");
                let pos_ap = approval.find("itxn_field ApprovalProgram\n");
                let pos_app = approval.find("itxn_field ApprovalProgramPages\n");
                let pos_cp = approval.find("itxn_field ClearStateProgram\n");
                let pos_cpp = approval.find("itxn_field ClearStateProgramPages\n");
                if !(pos_type < pos_type_enum && pos_ap < pos_app && pos_cp < pos_cpp) {
                    failures.push(format!(
                        "case `{}` reordered aliasing itxn_field ops:\n{approval}",
                        case.id
                    ));
                }
            }
            _ => {}
        }
    }

    assert!(
        failures.is_empty(),
        "{} parity contract(s) failed:\n\n{}",
        failures.len(),
        failures.join("\n========================================\n")
    );

    let out_root = root.join("target/test-out/puya_parity");
    let out_root_arg = out_root
        .to_str()
        .expect("parity output dir path is valid UTF-8")
        .to_string();
    let validate_stdout = run_python_artifact_check(
        &root,
        "tests/puya_parity/arc56_validate.py",
        &["--emit-root".to_string(), out_root_arg.clone()],
    );
    print!("{validate_stdout}");
    let compare_stdout = run_python_artifact_check(
        &root,
        "tests/puya_parity/arc56_compare.py",
        &[
            "--emit-root".to_string(),
            out_root_arg,
            "--summary".to_string(),
        ],
    );
    print!("{compare_stdout}");

    println!(
        "Compiled & verified {total_compiled} Puya parity contracts ({total_rust_bytes} B total approval bytecode, {total_rust_ops} TEAL ops)."
    );
}
