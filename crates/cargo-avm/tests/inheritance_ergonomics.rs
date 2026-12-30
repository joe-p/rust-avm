//! Integration tests for storage-aware contract composition:
//! `#[avm_sdk::contract_state]` + `#[flatten]` + generated `Deref`/`DerefMut`, stateful
//! interface traits with `Deref` supertraits, recursive ARC-56 storage/schema collection,
//! and flatten-vs-hand-flattened TEAL/ARC-56 equivalence.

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
    backend_dir.join(lib_name)
}

fn invalidate_crate_cache(target_dir: &Path, crate_name: &str) {
    let profile_dir = target_dir.join("avm-unknown-unknown/release");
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

struct FixtureOutputs {
    arc56: String,
    approval: String,
    clear: String,
    approval_bin: Vec<u8>,
    clear_bin: Vec<u8>,
}

/// Stages `tests/fixtures/<fixture_file>.rs` as its own crate, builds it via `cargo-avm`,
/// and returns the emitted ARC-56 JSON and approval/clear artifacts.
fn build_fixture(crate_name: &str, fixture_file: &str) -> FixtureOutputs {
    let root = workspace_root();
    let fixture_src = root
        .join("tests/fixtures")
        .join(format!("{fixture_file}.rs"));
    let lib_rs = fs::read_to_string(&fixture_src)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", fixture_src.display()));

    let fixture_dir = root.join("target/test-fixtures").join(crate_name);
    let src_dir = fixture_dir.join("src");
    let _ = fs::remove_dir_all(&fixture_dir);
    fs::create_dir_all(&src_dir).expect("create fixture src dir");
    let cargo_toml = format!(
        r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
avm-macros = {{ path = "{}" }}
avm-sdk = {{ path = "{}" }}

[workspace]
"#,
        root.join("crates/avm-macros").display(),
        root.join("crates/avm-sdk").display(),
    );
    fs::write(fixture_dir.join("Cargo.toml"), cargo_toml).expect("write fixture Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write fixture src/lib.rs");

    let cargo_avm = env!("CARGO_BIN_EXE_cargo-avm");
    let backend = backend_path();
    let shared_target_dir = root.join("target/avm-snapshot-target");
    let out_dir = root.join("target/test-out").join(crate_name);
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, crate_name);

    let output = Command::new(cargo_avm)
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(fixture_dir.join("Cargo.toml"))
        .arg("--backend")
        .arg(&backend)
        .arg("--out-dir")
        .arg(&out_dir)
        .output()
        .expect("invoke cargo-avm");
    assert!(
        output.status.success(),
        "cargo-avm build failed for `{crate_name}`:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let read_text = |ext: &str| {
        fs::read_to_string(out_dir.join(format!("{crate_name}.{ext}")))
            .unwrap_or_else(|e| panic!("read {crate_name}.{ext}: {e}"))
    };
    let read_bytes = |ext: &str| {
        fs::read(out_dir.join(format!("{crate_name}.{ext}")))
            .unwrap_or_else(|e| panic!("read {crate_name}.{ext}: {e}"))
    };

    FixtureOutputs {
        arc56: read_text("arc56.json"),
        approval: read_text("approval.teal"),
        clear: read_text("clear.teal"),
        approval_bin: read_bytes("approval.bin"),
        clear_bin: read_bytes("clear.bin"),
    }
}

fn assert_in_order(haystack: &str, needles: &[&str], context: &str) {
    let mut last_pos = 0;
    for needle in needles {
        let pos = haystack
            .find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}` in {context}:\n{haystack}"));
        assert!(
            pos >= last_pos,
            "`{needle}` out of order in {context}:\n{haystack}"
        );
        last_pos = pos;
    }
}

fn assert_selectors_present(teal: &str, selectors: &[(&str, &str)]) {
    for (sig, selector) in selectors {
        assert!(
            teal.contains(selector),
            "approval TEAL missing selector `{selector}` for `{sig}`:\n{teal}"
        );
    }
}

#[test]
fn contract_state_flatten_and_stateful_interfaces_emit_expected_arc56_and_teal() {
    let out = build_fixture("inheritance_ergonomics", "inheritance_ergonomics");

    assert!(
        out.arc56.contains("\"name\": \"InheritanceRewards\""),
        "arc56:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"global\": { \"ints\": 2, \"bytes\": 1 }"),
        "global schema totals missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"local\": { \"ints\": 1, \"bytes\": 1 }"),
        "local schema totals missing:\n{}",
        out.arc56
    );

    // Flattened base-state storage keys/maps appear in declared field order, followed by
    // the derived contract's own fields.
    assert_in_order(
        &out.arc56,
        &[
            "\"version\": { \"key\": \"dmVyc2lvbg==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
            "\"dao\": { \"key\": \"ZGFv\", \"keyType\": \"AVMString\", \"valueType\": \"address\" }",
            "\"counter\": { \"key\": \"Y291bnRlcg==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        ],
        "global state keys",
    );
    assert_in_order(
        &out.arc56,
        &[
            "\"owner\": { \"key\": \"b3duZXI=\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
            "\"flags\": { \"key\": \"ZmxhZ3M=\", \"keyType\": \"AVMString\", \"valueType\": \"AVMBytes\" }",
        ],
        "local state keys",
    );
    assert_in_order(
        &out.arc56,
        &[
            "\"stash\": { \"key\": \"c3Rhc2g=\", \"keyType\": \"AVMString\", \"valueType\": \"uint64\" }",
            "\"rawbox\": { \"key\": \"cmF3Ym94\", \"keyType\": \"AVMString\", \"valueType\": \"AVMBytes\" }",
            "\"vec\": { \"key\": \"dmVj\", \"keyType\": \"AVMString\", \"valueType\": \"uint64[]\" }",
        ],
        "box state keys",
    );
    assert!(
        out.arc56.contains(
            "\"gmap\": { \"prefix\": \"Z206\", \"keyType\": \"uint64\", \"valueType\": \"AVMUint64\" }"
        ),
        "global map prefix missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56.contains(
            "\"lmap\": { \"prefix\": \"bG06\", \"keyType\": \"uint64\", \"valueType\": \"AVMUint64\" }"
        ),
        "local map prefix missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56.contains(
            "\"bmap\": { \"prefix\": \"Ym06\", \"keyType\": \"address\", \"valueType\": \"uint64\" }"
        ),
        "box map prefix missing:\n{}",
        out.arc56
    );

    // Interface methods appear in interface declaration order; the explicit contract
    // override replaces `BaseOps::override_me` at the same position; contract-only methods
    // are appended afterwards.
    assert_in_order(
        &out.arc56,
        &[
            "\"name\": \"create\"",
            "\"name\": \"set_version\"",
            "\"name\": \"get_version\"",
            "\"name\": \"set_dao\"",
            "\"name\": \"set_local\"",
            "\"name\": \"get_local\"",
            "\"name\": \"gmap_put\"",
            "\"name\": \"lmap_put\"",
            "\"name\": \"bmap_put\"",
            "\"name\": \"stash_put\"",
            "\"name\": \"raw_put\"",
            "\"name\": \"vec_push\"",
            "\"name\": \"override_me\"",
            "\"name\": \"tag\"",
            "\"name\": \"bump_counter\"",
            "\"name\": \"base_helper_read\"",
        ],
        "ARC-56 method order",
    );
    assert_eq!(
        out.arc56.matches("\"name\": \"override_me\"").count(),
        1,
        "explicit override must not duplicate the interface method:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"actions\": { \"create\": [\"NoOp\"], \"call\": [] }"),
        "create-required interface method metadata missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56.contains("\"readonly\": true"),
        "readonly interface method metadata missing:\n{}",
        out.arc56
    );

    assert_selectors_present(
        &out.approval,
        &[
            ("create()void", "4c5c61ba"),
            ("set_version(uint64)void", "d4a59cdb"),
            ("get_version()uint64", "e3fc65f1"),
            ("set_dao(address)void", "9ac76b39"),
            ("set_local(uint64,byte[])void", "0b078676"),
            ("get_local()uint64", "d7c99f85"),
            ("gmap_put(uint64,uint64)void", "4937453f"),
            ("lmap_put(uint64,uint64)void", "88ffac49"),
            ("bmap_put(address,uint64)void", "63a55c05"),
            ("stash_put(uint64)void", "34635385"),
            ("raw_put(byte[])void", "22eee28d"),
            ("vec_push(uint64)void", "e241c5e1"),
            ("override_me()uint64", "f1ce15b0"),
            ("tag()uint64", "2db962f5"),
            ("bump_counter(uint64)uint64", "2311a1ff"),
            ("base_helper_read()uint64", "c64c8853"),
        ],
    );

    // Explicit override returns 99 (not the interface default 1), proving the router calls
    // the contract method rather than the stub/default trait body.
    assert!(
        out.approval.contains("0x151f7c750000000000000063"),
        "explicit `override_me` return 99 missing in approval TEAL:\n{}",
        out.approval
    );

    for op in [
        "app_global_get",
        "app_global_put",
        "app_local_get",
        "app_local_put",
        "box_create",
        "box_del",
        "box_len",
        "box_put",
        "box_replace",
        "box_resize",
    ] {
        assert!(
            out.approval.contains(op),
            "approval TEAL missing expected storage op `{op}`:\n{}",
            out.approval
        );
    }
}

#[test]
fn nested_flatten_chain_collects_transitive_storage_and_compiles_deref_access() {
    let out = build_fixture("inheritance_nested", "inheritance_nested");

    assert!(
        out.arc56.contains("\"name\": \"NestedInheritance\""),
        "arc56:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"global\": { \"ints\": 3, \"bytes\": 0 }"),
        "nested schema totals missing:\n{}",
        out.arc56
    );
    assert_in_order(
        &out.arc56,
        &[
            "\"base_u\": { \"key\": \"YmFzZV91\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
            "\"mid_u\": { \"key\": \"bWlkX3U=\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
            "\"own_u\": { \"key\": \"b3duX3U=\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        ],
        "nested global keys",
    );
    assert!(
        out.arc56.contains(
            "\"base_map\": { \"prefix\": \"bmI6\", \"keyType\": \"uint64\", \"valueType\": \"uint64\" }"
        ),
        "nested base map missing:\n{}",
        out.arc56
    );
    assert_in_order(
        &out.arc56,
        &["\"name\": \"inc\"", "\"name\": \"read\""],
        "nested method order",
    );
    assert_selectors_present(
        &out.approval,
        &[("inc()uint64", "fe9f966b"), ("read()uint64", "490e374f")],
    );
}

#[test]
fn multiple_flatten_fields_and_empty_state_count_storage_without_deref() {
    let out = build_fixture("inheritance_multi_flatten", "inheritance_multi_flatten");

    assert!(
        out.arc56.contains("\"name\": \"MultiFlatten\""),
        "arc56:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"global\": { \"ints\": 2, \"bytes\": 1 }"),
        "multi-flatten global schema totals missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"local\": { \"ints\": 1, \"bytes\": 0 }"),
        "multi-flatten local schema totals missing:\n{}",
        out.arc56
    );
    assert_in_order(
        &out.arc56,
        &[
            "\"alpha_u\": { \"key\": \"YWxwaGFfdQ==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
            "\"beta_s\": { \"key\": \"YmV0YV9z\", \"keyType\": \"AVMString\", \"valueType\": \"AVMBytes\" }",
            "\"own\": { \"key\": \"b3du\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        ],
        "multi-flatten global keys",
    );
    assert!(
        out.arc56.contains(
            "\"beta_l\": { \"key\": \"YmV0YV9s\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }"
        ),
        "multi-flatten local key missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56.contains(
            "\"alpha_map\": { \"prefix\": \"YW06\", \"keyType\": \"uint64\", \"valueType\": \"uint64\" }"
        ),
        "multi-flatten box map missing:\n{}",
        out.arc56
    );
    assert_selectors_present(
        &out.approval,
        &[
            ("touch(uint64)uint64", "7d79bf7c"),
            ("alpha_value()uint64", "3ae35e99"),
        ],
    );
}

#[test]
fn flattened_contract_matches_hand_flattened_contract_arc56_and_teal() {
    let derived = build_fixture("inheritance_equiv_derived", "inheritance_equiv_derived");
    let flat = build_fixture("inheritance_equiv_flat", "inheritance_equiv_flat");

    // Sanity-check that the pair really exercises the expected ABI/storage before asserting
    // exact equality.
    for out in [&derived, &flat] {
        assert!(
            out.arc56.contains("\"name\": \"InheritanceEquiv\""),
            "arc56:\n{}",
            out.arc56
        );
        assert!(
            out.arc56
                .contains("\"global\": { \"ints\": 3, \"bytes\": 1 }"),
            "global schema totals missing:\n{}",
            out.arc56
        );
        assert!(
            out.arc56
                .contains("\"local\": { \"ints\": 1, \"bytes\": 1 }"),
            "local schema totals missing:\n{}",
            out.arc56
        );
        assert_in_order(
            &out.arc56,
            &[
                "\"name\": \"bump\"",
                "\"name\": \"get\"",
                "\"name\": \"set_admin\"",
                "\"name\": \"touch_storage\"",
            ],
            "equivalence method order",
        );
        assert_selectors_present(
            &out.approval,
            &[
                ("bump(uint64)uint64", "e8b12c26"),
                ("get()uint64", "50ea81cb"),
                ("set_admin(address)void", "44f2c1be"),
                ("touch_storage(uint64,byte[])void", "1086d9b2"),
            ],
        );
    }

    assert_eq!(
        derived.arc56, flat.arc56,
        "ARC-56 output differs between flattened and hand-flattened contracts"
    );
    assert_eq!(
        derived.approval, flat.approval,
        "approval TEAL differs between flattened and hand-flattened contracts"
    );
    assert_eq!(
        derived.clear, flat.clear,
        "clear TEAL differs between flattened and hand-flattened contracts"
    );
    assert_eq!(
        derived.approval_bin, flat.approval_bin,
        "assembled approval bytecode differs between flattened and hand-flattened contracts"
    );
    assert_eq!(
        derived.clear_bin, flat.clear_bin,
        "assembled clear bytecode differs between flattened and hand-flattened contracts"
    );
}
