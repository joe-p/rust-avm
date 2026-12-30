//! Integration tests for trait-based `#[avm_sdk::contract_state]`:
//! - state traits with all storage handle getters, raw-identifier getters, key/value overrides,
//!   helper default methods, multiple traits, and a supertrait diamond
//! - interfaces with state-trait supertraits and default ABI bodies calling `self.<getter>()`
//! - combined direct contract fields + trait storage ARC-56 metadata/schema and explicit-first
//!   ABI method ordering
//! - generic state-trait impl instantiation (`GenericState<u64>`, `GenericAppState<AppId>` +
//!   `BoxRef`)
//! - trait-state vs direct-field byte-identical ARC-56, TEAL, and assembled bytecode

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
/// and returns the emitted ARC-56 JSON and approval TEAL.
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
fn trait_contract_state_emits_expected_arc56_and_teal() {
    let out = build_fixture("trait_contract_state", "trait_contract_state");

    assert!(
        out.arc56.contains("\"name\": \"TraitStateContract\""),
        "arc56:\n{}",
        out.arc56
    );

    // Schema totals are auto-counted across direct contract fields plus all implemented state
    // traits (deduplicated across the BaseState/FeeState/FactoryState diamond):
    // global ints = version, type, fee_bps, diamond_note, contract_u (5)
    // global bytes = dao, typed, factory (3)
    // local ints = owner (1); local bytes = flags (1)
    assert!(
        out.arc56
            .contains("\"global\": { \"ints\": 5, \"bytes\": 3 }"),
        "global schema totals missing/mis-counted:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"local\": { \"ints\": 1, \"bytes\": 1 }"),
        "local schema totals missing/mis-counted:\n{}",
        out.arc56
    );

    // Trait getter and direct contract field global keys, including raw-identifier `r#type`
    // canonicalized to key/field `"type"` and explicit key_type/value_type overrides.
    for key_entry in [
        "\"version\": { \"key\": \"dmVyc2lvbg==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        "\"dao\": { \"key\": \"ZGFv\", \"keyType\": \"AVMString\", \"valueType\": \"address\" }",
        "\"type\": { \"key\": \"dHlwZQ==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        "\"typed\": { \"key\": \"dHlwZWQ=\", \"keyType\": \"AVMBytes\", \"valueType\": \"byte[32]\" }",
        "\"fee_bps\": { \"key\": \"ZmVlX2Jwcw==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        "\"factory\": { \"key\": \"ZmFjdG9yeQ==\", \"keyType\": \"AVMString\", \"valueType\": \"address\" }",
        "\"diamond_note\": { \"key\": \"ZGlhbW9uZF9ub3Rl\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        "\"contract_u\": { \"key\": \"Y29udHJhY3RfdQ==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        "\"owner\": { \"key\": \"b3duZXI=\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }",
        "\"flags\": { \"key\": \"ZmxhZ3M=\", \"keyType\": \"AVMString\", \"valueType\": \"AVMBytes\" }",
        "\"stash\": { \"key\": \"c3Rhc2g=\", \"keyType\": \"AVMString\", \"valueType\": \"uint64\" }",
        "\"rawbox\": { \"key\": \"cmF3Ym94\", \"keyType\": \"AVMString\", \"valueType\": \"AVMBytes\" }",
        "\"vec\": { \"key\": \"dmVj\", \"keyType\": \"AVMString\", \"valueType\": \"uint64[]\" }",
    ] {
        assert!(
            out.arc56.contains(key_entry),
            "missing state key entry `{key_entry}`:\n{}",
            out.arc56
        );
    }

    // Diamond deduplication: BaseState getters must appear exactly once in metadata.
    for unique_key in [
        "\"version\": {",
        "\"dao\": {",
        "\"type\": {",
        "\"typed\": {",
        "\"owner\": {",
        "\"flags\": {",
        "\"gmap\": {",
        "\"lmap\": {",
        "\"bmap\": {",
        "\"stash\": {",
        "\"rawbox\": {",
        "\"vec\": {",
        "\"fee_bps\": {",
    ] {
        assert_eq!(
            out.arc56.matches(unique_key).count(),
            1,
            "expected storage entry `{unique_key}` exactly once after diamond dedup:\n{}",
            out.arc56
        );
    }

    for map_entry in [
        "\"gmap\": { \"prefix\": \"Z206\", \"keyType\": \"uint64\", \"valueType\": \"AVMUint64\" }",
        "\"lmap\": { \"prefix\": \"bG06\", \"keyType\": \"uint64\", \"valueType\": \"AVMUint64\" }",
        "\"bmap\": { \"prefix\": \"Ym06\", \"keyType\": \"address\", \"valueType\": \"uint64\" }",
        "\"fee_boxes\": { \"prefix\": \"ZmI6\", \"keyType\": \"uint64\", \"valueType\": \"uint64\" }",
        "\"contract_map\": { \"prefix\": \"Y2I6\", \"keyType\": \"address\", \"valueType\": \"uint64\" }",
    ] {
        assert!(
            out.arc56.contains(map_entry),
            "missing map entry `{map_entry}`:\n{}",
            out.arc56
        );
    }

    // With `method_order = "explicit_first"`, explicit contract methods come first in
    // declaration order, then BaseOps methods (from its FactoryState supertrait getters) and
    // MetaOps methods in interface order. The explicit `override_me` replaces the interface
    // method at its explicit position and must not be duplicated.
    assert_in_order(
        &out.arc56,
        &[
            "\"name\": \"bump_counter\"",
            "\"name\": \"contract_map_put\"",
            "\"name\": \"override_me\"",
            "\"name\": \"helper_read\"",
            "\"name\": \"factory_read\"",
            "\"name\": \"set_version\"",
            "\"name\": \"set_dao\"",
            "\"name\": \"set_local\"",
            "\"name\": \"get_version\"",
            "\"name\": \"get_local\"",
            "\"name\": \"gmap_put\"",
            "\"name\": \"lmap_put\"",
            "\"name\": \"bmap_put\"",
            "\"name\": \"stash_put\"",
            "\"name\": \"raw_put\"",
            "\"name\": \"vec_push\"",
            "\"name\": \"type_put\"",
            "\"name\": \"typed_put\"",
            "\"name\": \"fee_put\"",
            "\"name\": \"factory_put\"",
            "\"name\": \"tag\"",
        ],
        "ARC-56 explicit-first method order",
    );
    assert_eq!(
        out.arc56.matches("\"name\": \"override_me\"").count(),
        1,
        "explicit override must not duplicate the interface method:\n{}",
        out.arc56
    );

    assert_selectors_present(
        &out.approval,
        &[
            ("bump_counter(uint64)uint64", "2311a1ff"),
            ("contract_map_put(address,uint64)void", "74b5861f"),
            ("override_me()uint64", "f1ce15b0"),
            ("helper_read()uint64", "74e9afcd"),
            ("factory_read()address", "18d7aea7"),
            ("set_version(uint64)void", "d4a59cdb"),
            ("set_dao(address)void", "9ac76b39"),
            ("set_local(uint64,byte[])void", "0b078676"),
            ("get_version()uint64", "e3fc65f1"),
            ("get_local()uint64", "d7c99f85"),
            ("gmap_put(uint64,uint64)void", "4937453f"),
            ("lmap_put(uint64,uint64)void", "88ffac49"),
            ("bmap_put(address,uint64)void", "63a55c05"),
            ("stash_put(uint64)void", "34635385"),
            ("raw_put(byte[])void", "22eee28d"),
            ("vec_push(uint64)void", "e241c5e1"),
            ("type_put(uint64)void", "e481d457"),
            ("typed_put(byte[])void", "b2ed35ca"),
            ("fee_put(uint64,uint64,uint64)void", "a7f6665f"),
            ("factory_put(address,uint64)void", "afd363e2"),
            ("tag()uint64", "2db962f5"),
        ],
    );

    // Explicit override returns 99 (not the BaseOps default 1), proving the router calls the
    // contract method rather than the interface default body.
    assert!(
        out.approval.contains("0x151f7c750000000000000063"),
        "explicit `override_me` return 99 missing in approval TEAL:\n{}",
        out.approval
    );

    // All storage kinds used by getters/direct fields must lower to AVM storage ops.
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
fn generic_trait_contract_state_instantiates_value_type() {
    let out = build_fixture(
        "trait_contract_state_generic",
        "trait_contract_state_generic",
    );

    assert!(
        out.arc56.contains("\"name\": \"TraitStateGeneric\""),
        "arc56:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"global\": { \"ints\": 2, \"bytes\": 0 }"),
        "generic trait global schema totals missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56.contains(
            "\"g\": { \"key\": \"Zw==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }"
        ),
        "generic state trait `g` key missing or wrong instantiated value type:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"own\": { \"key\": \"b3du\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }"),
        "direct contract key missing:\n{}",
        out.arc56
    );

    assert_in_order(
        &out.arc56,
        &[
            "\"name\": \"set_g\"",
            "\"name\": \"get_g\"",
            "\"name\": \"own_get\"",
        ],
        "generic trait ARC-56 method order",
    );
    assert_selectors_present(
        &out.approval,
        &[
            ("set_g(uint64)void", "cbbf76c7"),
            ("get_g()uint64", "98ec2c36"),
            ("own_get()uint64", "07ed4477"),
        ],
    );
    for op in ["app_global_get", "app_global_put"] {
        assert!(
            out.approval.contains(op),
            "approval TEAL missing expected storage op `{op}`:\n{}",
            out.approval
        );
    }
}


#[test]
fn generic_app_state_variance_instantiates_appid_and_box_ref() {
    let out = build_fixture("trait_contract_state_variance", "trait_contract_state_variance");

    assert!(
        out.arc56.contains("\"name\": \"TraitStateVariance\""),
        "arc56:\n{}",
        out.arc56
    );
    assert!(
        out.arc56
            .contains("\"global\": { \"ints\": 2, \"bytes\": 0 }"),
        "variance fixture global schema totals missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56.contains(
            "\"app\": { \"key\": \"YXBw\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }"
        ),
        "generic AppId getter key missing or wrong instantiated value type:\n{}",
        out.arc56
    );
    assert!(
        out.arc56.contains(
            "\"raw_ref\": { \"key\": \"cmF3X3JlZg==\", \"keyType\": \"AVMString\", \"valueType\": \"AVMBytes\" }"
        ),
        "BoxRef getter key missing:\n{}",
        out.arc56
    );
    assert!(
        out.arc56.contains(
            "\"own\": { \"key\": \"b3du\", \"keyType\": \"AVMString\", \"valueType\": \"AVMUint64\" }"
        ),
        "direct contract key missing:\n{}",
        out.arc56
    );
    assert_in_order(
        &out.arc56,
        &[
            "\"name\": \"set_app\"",
            "\"name\": \"get_app\"",
            "\"name\": \"raw_put\"",
            "\"name\": \"own_get\"",
        ],
        "variance fixture ARC-56 method order",
    );
    for op in ["app_global_get", "app_global_put", "box_put"] {
        assert!(
            out.approval.contains(op),
            "approval TEAL missing expected storage op `{op}`:\n{}",
            out.approval
        );
    }
}

#[test]
fn trait_state_contract_matches_direct_field_contract_arc56_and_teal() {
    let trait_state = build_fixture("trait_state_equiv_trait", "trait_state_equiv_trait");
    let direct = build_fixture("trait_state_equiv_direct", "trait_state_equiv_direct");

    for out in [&trait_state, &direct] {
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
        trait_state.arc56, direct.arc56,
        "ARC-56 output differs between trait-state and direct-field contracts"
    );
    assert_eq!(
        trait_state.approval, direct.approval,
        "approval TEAL differs between trait-state and direct-field contracts"
    );
    assert_eq!(
        trait_state.clear, direct.clear,
        "clear TEAL differs between trait-state and direct-field contracts"
    );
    assert_eq!(
        trait_state.approval_bin, direct.approval_bin,
        "assembled approval bytecode differs between trait-state and direct-field contracts"
    );
    assert_eq!(
        trait_state.clear_bin, direct.clear_bin,
        "assembled clear bytecode differs between trait-state and direct-field contracts"
    );
}
