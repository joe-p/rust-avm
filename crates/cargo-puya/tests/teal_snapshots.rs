use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;


/// Decodes a PC-indexed Source Map v3 `mappings` string into
/// `(pc, source_idx, line_1based, col_0based)` entries (test-local helper).
fn decode_pc_mappings(mappings: &str) -> Result<Vec<(usize, usize, u32, u32)>, String> {
    fn b64_decode_digit(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    fn decode_vlq(input: &str) -> Result<Vec<i64>, String> {
        let mut out = Vec::new();
        let mut result: u64 = 0;
        let mut shift: u32 = 0;
        for ch in input.bytes() {
            let digit = b64_decode_digit(ch)
                .ok_or_else(|| format!("invalid Base64-VLQ character `{}`", ch as char))?;
            let continuation = (digit & 0x20) != 0;
            let payload = u64::from(digit & 0x1f);
            if shift >= 64 {
                return Err("VLQ integer overflow".to_string());
            }
            result |= payload << shift;
            shift += 5;
            if !continuation {
                let is_neg = (result & 1) != 0;
                let mag = (result >> 1) as i64;
                out.push(if is_neg { -mag } else { mag });
                result = 0;
                shift = 0;
            }
        }
        if shift != 0 {
            return Err("truncated Base64-VLQ sequence".to_string());
        }
        Ok(out)
    }

    let mut entries = Vec::new();
    let mut cur_src: i64 = 0;
    let mut cur_line: i64 = 0;
    let mut cur_col: i64 = 0;
    for (pc, seg) in mappings.split(';').enumerate() {
        if seg.is_empty() {
            continue;
        }
        let vals = decode_vlq(seg)?;
        if vals.len() >= 4 {
            cur_src += vals[1];
            cur_line += vals[2];
            cur_col += vals[3];
            entries.push((pc, cur_src as usize, (cur_line + 1) as u32, cur_col as u32));
        }
    }
    Ok(entries)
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

/// Invalidates only `crate_name`'s cached artifacts inside `target_dir` so `core` and
/// `compiler_builtins` remain cached while the contract crate always rebuilds against the
/// latest `librustc_codegen_puya.so`.
fn invalidate_crate_cache(target_dir: &Path, mode: &str, crate_name: &str) {
    let profile_dir = target_dir.join("puya-unknown-unknown").join(mode);
    let _ = fs::remove_dir_all(profile_dir.join("build").join(crate_name));
    let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.approval.teal")));
    let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.clear.teal")));
    let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.arc56.json")));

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

/// Compiles a contract crate at `manifest_path` using `cargo-puya` (sharing a common
/// `CARGO_TARGET_DIR` so `core` and `compiler_builtins` are only built once) and returns
/// `(approval_teal, optional_clear_teal, optional_arc56_json)`.
fn compile_manifest_full(
    manifest_path: &Path,
    crate_name: &str,
    debug: bool,
) -> (String, Option<String>, Option<String>) {
    let root = workspace_root();
    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend = backend_path();
    let shared_target_dir = root.join("target/puya-snapshot-target");
    let mode = if debug { "debug" } else { "release" };
    let out_dir = root
        .join("target/test-out/snapshots")
        .join(format!("{crate_name}_{mode}"));
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, mode, crate_name);

    let mut cmd = Command::new(cargo_puya);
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

    let output = cmd.output().expect("invoke cargo-puya");
    assert!(
        output.status.success(),
        "cargo-puya build failed for `{crate_name}` ({mode}):\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let approval_name = format!("{crate_name}.approval.teal");
    let clear_name = format!("{crate_name}.clear.teal");
    let arc56_name = format!("{crate_name}.arc56.json");

    let approval = read_artifact(&out_dir, &shared_target_dir, mode, &approval_name)
        .unwrap_or_else(|| panic!("missing {approval_name}"));
    let clear = read_artifact(&out_dir, &shared_target_dir, mode, &clear_name);
    let arc56 = read_artifact(&out_dir, &shared_target_dir, mode, &arc56_name);
    (approval, clear, arc56)
}

fn compile_manifest_to_teal(
    manifest_path: &Path,
    crate_name: &str,
    debug: bool,
) -> (String, Option<String>) {
    let (approval, clear, _) = compile_manifest_full(manifest_path, crate_name, debug);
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
    let target_profile_dir = shared_target_dir.join("puya-unknown-unknown").join(mode);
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
        teal.contains("    assert\n"),
        "expected panic branches to collapse to `assert`/`err`:\n{teal}"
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
        clear.starts_with("#pragma version 11\n")
            && clear.contains("main:\n    pushint 1\n    return\n"),
        "expected direct void clear entry with implicit approve:\n{clear}"
    );
    assert_teal_snapshot!("dual_entry_sub64_approval", approval);
    assert_teal_snapshot!("dual_entry_sub64_clear", clear);
}

#[test]
fn snapshot_bytes_eq_long() {
    let (teal, _) = compile_fixture("bytes_eq_long", "bytes_eq_long", false);
    assert!(
        teal.contains("    ==\n") && teal.contains("    !=\n"),
        "expected polymorphic `==`/`!=` for >64-byte Bytes comparisons:\n{teal}"
    );
    assert!(
        !teal.contains("b==") && !teal.contains("b!="),
        "Bytes comparisons must not lower to BigUint `b==`/`b!=`:\n{teal}"
    );
    assert_teal_snapshot!("bytes_eq_long", teal);
}

#[test]
fn snapshot_sdk_storage_intrinsics() {
    let (teal, _) = compile_fixture("sdk_storage_intrinsics", "sdk_storage_intrinsics", false);
    assert!(teal.contains("    txn Sender\n"), "missing txn Sender:\n{teal}");
    assert!(teal.contains("    app_global_get\n"), "missing app_global_get:\n{teal}");
    assert!(teal.contains("    app_global_put\n"), "missing app_global_put:\n{teal}");
    assert!(teal.contains("    box_get\n"), "missing box_get:\n{teal}");
    assert!(teal.contains("    box_put\n"), "missing box_put:\n{teal}");
    assert!(teal.contains("    b+\n"), "missing BigUInt b+:\n{teal}");
    assert!(teal.contains("    sha256\n"), "missing sha256:\n{teal}");
    assert!(teal.contains("    itxn_submit\n"), "missing itxn_submit:\n{teal}");
    assert_teal_snapshot!("sdk_storage_intrinsics", teal);
}

#[test]
fn snapshot_sroa_structs_enums() {
    let (teal, _) = compile_fixture("sroa_structs_enums", "sroa_structs_enums", false);
    assert!(
        teal.contains("    proto 4 4\n"),
        "expected SROA 4-arg 4-return make_rect:\n{teal}"
    );
    assert!(
        teal.contains("    proto 4 2\n"),
        "expected SROA 4-arg 2-return Option<u64> checked_area:\n{teal}"
    );
    assert_teal_snapshot!("sroa_structs_enums", teal);
}

#[test]
fn snapshot_packed_struct() {
    let (teal, _) = compile_fixture("packed_struct", "packed_struct", false);
    assert!(
        teal.contains("    extract_uint64\n"),
        "expected packed u64 extract_uint64:\n{teal}"
    );
    assert!(
        teal.contains("    extract_uint32\n"),
        "expected packed u32 extract_uint32:\n{teal}"
    );
    assert!(
        teal.contains("    replace2 32\n") && teal.contains("    replace2 40\n"),
        "expected packed field mutation replace2 32 / replace2 40:\n{teal}"
    );
    assert!(
        teal.contains("    setbyte\n"),
        "expected packed bool mutation setbyte:\n{teal}"
    );
    assert_teal_snapshot!("packed_struct", teal);
}

#[test]
fn snapshot_mut_ref_copy_in_out() {
    let (teal, _) = compile_fixture("mut_ref_copy_in_out", "mut_ref_copy_in_out", false);
    // `add_one(&mut self, delta: u64)` -> proto 3 2 (2 slots for &mut Accumulator + 1 delta, returns 2 mutated slots).
    assert!(
        teal.contains("    proto 3 2\n"),
        "expected copy-in/copy-out proto 3 2 for add_one:\n{teal}"
    );
    // `add_twice(&mut self, delta: u64) -> u64` -> proto 3 3 (returns u64 + 2 mutated slots).
    assert!(
        teal.contains("    proto 3 3\n"),
        "expected copy-in/copy-out proto 3 3 for add_twice:\n{teal}"
    );
    // `bump(x: &mut u64, inc: u64)` -> proto 2 1 (returns mutated u64).
    assert!(
        teal.contains("    proto 2 1\n"),
        "expected copy-in/copy-out proto 2 1 for bump:\n{teal}"
    );
    assert_teal_snapshot!("mut_ref_copy_in_out", teal);
}

#[test]
fn snapshot_counter_arc4_and_arc56() {
    let manifest = workspace_root().join("examples/counter_arc4/Cargo.toml");
    let (approval, clear, arc56) = compile_manifest_full(&manifest, "counter_arc4", false);
    let clear = clear.expect("expected counter_arc4.clear.teal");
    let arc56 = arc56.expect("expected counter_arc4.arc56.json");

    // Verify ARC-4 router opcodes and 0x151f7c75 return log prefix (pooled in bytecblock or pushbytes).
    assert!(
        approval.contains("    txna ApplicationArgs 0\n"),
        "expected ARC-4 selector read via txna ApplicationArgs 0:\n{approval}"
    );
    assert!(
        approval.contains("0x151f7c75"),
        "expected ARC-4 ABI log return prefix 0x151f7c75:\n{approval}"
    );
    assert!(approval.contains("    log\n"), "expected log opcode:\n{approval}");

    // Verify ARC-56 JSON metadata fields.
    assert!(arc56.contains("\"name\": \"Counter\""), "arc56:\n{arc56}");
    assert!(arc56.contains("\"name\": \"increment\""), "arc56:\n{arc56}");
    assert!(arc56.contains("\"name\": \"get_count\""), "arc56:\n{arc56}");
    assert!(arc56.contains("\"name\": \"set_user\""), "arc56:\n{arc56}");
    assert!(arc56.contains("\"UserInfo\""), "arc56:\n{arc56}");
    assert!(arc56.contains("\"global\": { \"ints\": 1, \"bytes\": 1 }"), "arc56:\n{arc56}");

    assert_teal_snapshot!("counter_arc4_approval", approval);
    assert_teal_snapshot!("counter_arc4_clear", clear);
    assert_teal_snapshot!("counter_arc4_arc56", arc56);

    // Verify VLQ source map emission for counter_arc4 approval & clear programs.
    let root = workspace_root();
    let out_dir = root.join("target/test-out/snapshots/counter_arc4_release");
    let shared_target_dir = root.join("target/puya-snapshot-target");
    let approval_map = read_artifact(
        &out_dir,
        &shared_target_dir,
        "release",
        "counter_arc4.approval.teal.map",
    )
    .expect("expected counter_arc4.approval.teal.map");
    assert!(approval_map.contains("\"version\": 3"), "map:\n{approval_map}");
    assert!(
        approval_map.contains("\"file\": \"counter_arc4.approval.teal\""),
        "map:\n{approval_map}"
    );
    assert!(
        approval_map.contains("\"src/lib.rs\""),
        "expected Rust source file in approval source map:\n{approval_map}"
    );
    let mappings = approval_map
        .lines()
        .find(|l| l.trim_start().starts_with("\"mappings\":"))
        .and_then(|l| l.split('"').nth(3))
        .expect("mappings string");
    let decoded = decode_pc_mappings(mappings).expect("valid VLQ mappings");
    assert!(
        !decoded.is_empty(),
        "expected non-empty PC-to-Rust source map entries"
    );
    // Verify at least one PC maps to Counter's method lines in examples/counter_arc4/src/lib.rs.
    assert!(
        decoded.iter().any(|&(_, _, line, _)| (25..=56).contains(&line)),
        "expected PC mappings pointing to Counter methods (lines 25..=56), got: {decoded:?}"
    );
}

#[test]
fn snapshot_icf_monomorph_folds_appid_and_assetid() {
    let (teal, _) = compile_fixture("icf_monomorph", "icf_monomorph", false);
    // Both `hash_id::<AppId>` and `hash_id::<AssetId>` must fold into a single `hash_id_0:` subroutine.
    let hash_id_defs = teal
        .lines()
        .filter(|l| l.starts_with("hash_id_") && l.ends_with(':'))
        .count();
    assert_eq!(
        hash_id_defs, 1,
        "expected ICF to fold hash_id::<AppId> and hash_id::<AssetId> into 1 subroutine:\n{teal}"
    );
    let call_count = teal
        .lines()
        .filter(|l| l.trim() == "callsub hash_id_0")
        .count();
    assert_eq!(
        call_count, 2,
        "expected both calls to target canonical hash_id_0:\n{teal}"
    );
    assert_teal_snapshot!("icf_monomorph", teal);
}

#[test]
fn inferred_nested_method_and_event_selectors() {
    let (teal, _) = compile_fixture("inferred_nested_selectors", "inferred_nested_selectors", false);
    // SHA-512/256("emit_nested((uint64,(uint64,uint64),byte[4]))(uint64,(uint64,uint64),byte[4])")[..4]
    assert!(
        teal.contains("0xe8360c5e"),
        "expected inferred method selector 0xe8360c5e in approval TEAL:\n{teal}"
    );
    // SHA-512/256("NestedEvent((uint64,(uint64,uint64),byte[4]),byte[4])")[..4]
    assert!(
        teal.contains("0xb9ac0ef2"),
        "expected inferred ARC-28 event selector 0xb9ac0ef2 in approval TEAL:\n{teal}"
    );
    // SHA-512/256("get_selector()byte[]")[..4]
    assert!(
        teal.contains("0xa51cd0a7"),
        "expected inferred method selector 0xa51cd0a7 in approval TEAL:\n{teal}"
    );
}
