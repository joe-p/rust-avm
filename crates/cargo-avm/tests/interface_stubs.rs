//! Focused integration test for `#[avm_sdk::interface]` / `interface_stub_impl!`:
//! interface composition, default stubs, trait-impl overrides, explicit contract methods,
//! ARC-56 method/action/schema metadata, and selector emission.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CRATE_NAME: &str = "interface_stubs";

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

#[test]
fn interface_stubs_compose_into_contract_router_and_arc56() {
    let root = workspace_root();
    let fixture_src = root.join("tests/fixtures").join(format!("{CRATE_NAME}.rs"));
    let lib_rs = fs::read_to_string(&fixture_src)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", fixture_src.display()));

    let fixture_dir = root.join("target/test-fixtures").join(CRATE_NAME);
    let src_dir = fixture_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create fixture src dir");
    let cargo_toml = format!(
        r#"[package]
name = "{CRATE_NAME}"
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
    let out_dir = root.join("target/test-out").join(CRATE_NAME);
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, CRATE_NAME);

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
        "cargo-avm build failed for `{CRATE_NAME}`:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let arc56 = fs::read_to_string(out_dir.join(format!("{CRATE_NAME}.arc56.json")))
        .expect("read arc56.json");
    let approval = fs::read_to_string(out_dir.join(format!("{CRATE_NAME}.approval.teal")))
        .expect("read approval.teal");

    assert!(arc56.contains("\"name\": \"ViaStub\""), "arc56:\n{arc56}");
    assert!(
        arc56.contains("\"global\": { \"ints\": 1, \"bytes\": 0 }"),
        "arc56 schema:\n{arc56}"
    );
    assert!(
        arc56.contains("\"counter\": { \"key\": \"Y291bnRlcg==\""),
        "arc56 state key:\n{arc56}"
    );

    // Interface methods appear in declaration order, followed by contract-only methods.
    let ordered_names = [
        "create",
        "bump",
        "get",
        "update_it",
        "echo_addr",
        "named_ping",
        "tail",
        "extra",
    ];
    let mut last_pos = 0;
    for name in ordered_names {
        let pattern = format!("\"name\": \"{name}\"");
        let pos = arc56
            .find(&pattern)
            .unwrap_or_else(|| panic!("missing ABI method `{name}` in ARC-56:\n{arc56}"));
        assert!(
            pos >= last_pos,
            "method `{name}` out of order in ARC-56:\n{arc56}"
        );
        last_pos = pos;
    }
    assert!(
        !arc56.contains("\"name\": \"ping\""),
        "`#[method(name = \"named_ping\")]` override leaked Rust name:\n{arc56}"
    );
    assert!(
        arc56.contains("\"actions\": { \"create\": [\"NoOp\"], \"call\": [] }"),
        "missing create action metadata:\n{arc56}"
    );
    assert!(
        arc56.contains("\"actions\": { \"create\": [], \"call\": [\"UpdateApplication\"] }"),
        "missing UpdateApplication action metadata:\n{arc56}"
    );
    assert!(
        arc56.contains("\"readonly\": true"),
        "missing readonly method metadata:\n{arc56}"
    );
    assert!(
        arc56.contains("\"name\": \"who\""),
        "missing account arg name metadata:\n{arc56}"
    );

    // Exact selector bytes emitted for every interface/default/override/contract method.
    for selector in [
        "4c5c61ba", // create()void
        "da13ace8", // bump(uint64)void
        "50ea81cb", // get()uint64
        "92a58539", // update_it()void
        "46d9231e", // echo_addr(address,byte[])byte[]
        "4df68eba", // named_ping(uint64)uint64
        "119c5d53", // tail()void
        "4256399b", // extra()uint64
    ] {
        assert!(
            approval.contains(selector),
            "approval TEAL missing selector `{selector}`:\n{approval}"
        );
    }
}
