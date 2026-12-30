//! Integration coverage for Phase 5B `compile_contract!` / `Arc4Create` child embedding:
//! builds a parent + multi-page child via `cargo-avm`, embeds the child from the Phase 5A
//! artifact env vars, and verifies selectors, schema totals, schema fields, program pages,
//! extra pages, metadata and item/expression macro forms.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
    let sdk_path = root.join("crates/avm-sdk");
    let crate_dir = root
        .join("target/test-fixtures/compiled-contract-embedding")
        .join(dir_name);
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
avm-sdk = {{ path = "{}" }}

{metadata_block}
[workspace]
"#,
        sdk_path.display(),
    );
    fs::write(crate_dir.join("Cargo.toml"), cargo_toml).expect("write fixture Cargo.toml");
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write fixture src/lib.rs");
    crate_dir.join("Cargo.toml")
}

fn run_cargo_avm(target_dir: &Path, manifest_path: &Path, backend: &Path, out_dir: &Path) -> Output {
    let cargo_avm = env!("CARGO_BIN_EXE_cargo-avm");
    Command::new(cargo_avm)
        .env("CARGO_TARGET_DIR", target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(manifest_path)
        .arg("--backend")
        .arg(backend)
        .arg("--out-dir")
        .arg(out_dir)
        .output()
        .expect("invoke cargo-avm")
}

fn assert_success(output: &Output, label: &str) {
    assert!(
        output.status.success(),
        "{label} failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

const CHILD_SOURCE: &str = r#"#![no_std]
use avm_sdk::{Bytes, GlobalState, LocalState, String, clear, template_var};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(state_totals(
    global_uints = 2,
    global_bytes = 1,
    local_uints = 1,
    local_bytes = 2
))]
pub struct Child {
    pub greeting: GlobalState<String>,
    pub count: GlobalState<u64>,
    pub extra_count: GlobalState<u64>,
    #[state(key = "local")]
    pub local: LocalState<u64>,
    #[state(key = "local_bytes")]
    pub local_bytes: LocalState<String>,
}

#[avm_sdk::contract]
impl Child {
    #[avm_sdk::init]
    pub fn init(&self) {
        self.greeting.set(template_var::<String>("GREETING"));
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, greeting: String) -> u64 {
        self.greeting.set(greeting);
        self.count.set(7);
        self.extra_count.set(9);
        123
    }

    #[avm_sdk::method]
    pub fn greet(&self, name: String) -> String {
        self.greeting.value().concat(String::from_str(" ")).concat(name)
    }

    #[avm_sdk::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[avm_sdk::method]
    pub fn dump(&self, index: u64) -> Bytes {
        // Keep a 4096-byte literal in the approval program so the child spans two pages.
        const BIG: [u8; 4096] = [0xa5; 4096];
        Bytes::from_slice(&BIG).extract(index, 1)
    }
}

#[clear]
pub fn clear_state() {}
"#;

const PARENT_SOURCE: &str = r#"#![no_std]
use avm_sdk::{arc4::{AbiPayment, Arc4Create}, AppId, Address, Bytes, String};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    avm_sdk::abort()
}

avm_sdk::compile_contract!(pub struct Child = "child");

#[avm_sdk::contract]
pub struct Parent;

#[avm_sdk::contract]
impl Parent {
    #[avm_sdk::method]
    pub fn create_child(&self, greeting: String) -> AppId {
        let child = Child::CONTRACT;
        let (app, value) = Arc4Create::new(&child, Child::METHOD_CREATE)
            .args((greeting,))
            .submit_created_ret::<u64>();
        avm_sdk::assert(value == 123);
        app
    }

    #[avm_sdk::method]
    pub fn create_child_expr(&self, greeting: String) -> AppId {
        let child = avm_sdk::compile_contract!("child");
        Arc4Create::new(&child, Child::METHOD_CREATE)
            .args((greeting,))
            .submit_created()
    }

    #[avm_sdk::method]
    pub fn create_child_by_name(&self, greeting: String) -> AppId {
        Arc4Create::new_named(&Child::CONTRACT, "create")
            .args((greeting,))
            .submit_created()
    }

    #[avm_sdk::method]
    pub fn create_child_tmpl(&self, greeting: String) -> AppId {
        let child = avm_sdk::compile_contract!("child", template_vars = { "GREETING": "hey" });
        Arc4Create::new(&child, Child::METHOD_CREATE)
            .args((greeting,))
            .submit_created()
    }

    #[avm_sdk::method]
    pub fn create_child_in_group(&self, greeting: String, receiver: Address) -> AppId {
        let child = Child::CONTRACT;
        let group = AbiPayment::new(receiver, 1).begin_counted_group();
        let receipt = group
            .call(Arc4Create::new(&child, Child::METHOD_CREATE).args((greeting,)))
            .submit_receipt();
        receipt.created_application_id_at(1)
    }

    #[avm_sdk::method]
    pub fn lookup_child_selector(&self) -> Bytes {
        Child::method_selector("create").unwrap_or_else(|| Bytes::empty())
    }

    #[avm_sdk::method]
    pub fn child_metadata(&self) -> Bytes {
        let mut out = Bytes::from_slice(Child::METHOD_CREATE);
        out = out.concat(Bytes::from_slice(Child::APPROVAL_PROGRAM_PAGE_0));
        out = out.concat(Bytes::from_slice(Child::APPROVAL_PROGRAM_PAGE_1));
        out = out.concat(Bytes::from_u64(Child::GLOBAL_UINTS));
        out = out.concat(Bytes::from_u64(Child::GLOBAL_BYTES));
        out = out.concat(Bytes::from_u64(Child::LOCAL_UINTS));
        out = out.concat(Bytes::from_u64(Child::LOCAL_BYTES));
        out = out.concat(Bytes::from_u64(Child::EXTRA_PROGRAM_PAGES));
        out = out.concat(Bytes::from_u64(Child::APPROVAL_PROGRAM_PAGE_COUNT));
        out = out.concat(Bytes::from_u64(Child::CLEAR_STATE_PROGRAM_PAGE_COUNT));
        out
    }

    #[avm_sdk::method]
    pub fn child_metadata_strings(&self) -> Bytes {
        let mut out = Bytes::from_str(Child::METHOD_METADATA);
        out = out.concat(Bytes::from_str(Child::TEMPLATE_VARIABLES));
        out = out.concat(Bytes::from_str(Child::ALIAS));
        out
    }
}
"#;

#[test]
fn compile_contract_embeds_child_and_creation_deploys_it() {
    let root = workspace_root();
    let target_dir = root.join("target/avm-compiled-contract-embedding-target");
    let profile_dir = target_dir.join("avm-unknown-unknown/release");
    let child_artifact_dir = profile_dir.join("avm-children/child");

    for crate_name in ["child_contract", "parent_contract"] {
        invalidate_crate_cache(&target_dir, crate_name);
    }
    let _ = fs::remove_dir_all(&child_artifact_dir);

    let _child_dir = write_crate("child_contract", "child_contract", CHILD_SOURCE, None);
    let parent_dir = write_crate(
        "parent_contract",
        "parent_contract",
        PARENT_SOURCE,
        Some("[package.metadata.avm.child_contracts]\nchild = \"../child_contract\"\n"),
    );
    let parent_out = root.join("target/test-out/compiled_contract_embedding");
    let _ = fs::remove_dir_all(&parent_out);

    let output = run_cargo_avm(&target_dir, &parent_dir, &backend_path(), &parent_out);
    assert_success(&output, "parent+child compile_contract build");

    // Child artifact layout & multi-page approval program.
    let approval_bin_path = child_artifact_dir.join("child_contract.approval.bin");
    let approval_bin = fs::read(&approval_bin_path).expect("read child approval.bin");
    let clear_bin = fs::read(child_artifact_dir.join("child_contract.clear.bin"))
        .expect("read child clear.bin");
    assert!(!approval_bin.is_empty());
    assert!(!clear_bin.is_empty());
    assert!(
        approval_bin.len() > 4096,
        "expected child approval program to exceed one 4096-byte page, got {} bytes",
        approval_bin.len()
    );

    let artifact_json = fs::read_to_string(child_artifact_dir.join("artifact.json"))
        .expect("read artifact.json");
    assert!(artifact_json.contains("\"crateName\": \"child_contract\""));

    let parent_teal_path = parent_out.join("parent_contract.approval.teal");
    let parent_teal = fs::read_to_string(&parent_teal_path).expect("read parent approval.teal");

    // Child selectors embedded in the parent approval program:
    // create(string)uint64 = 0x38d006d9, greet(string)string = 0xd0a28200.
    assert!(
        parent_teal.contains("0x38d006d9"),
        "expected embedded child create selector in parent TEAL"
    );
    assert!(
        parent_teal.contains("0xd0a28200"),
        "expected embedded child greet selector metadata in parent TEAL"
    );
    // Child schema totals (2,1,1,2) and extra pages/page counts are embedded as constants.
    assert!(parent_teal.contains("itxn_field GlobalNumUint"));
    assert!(parent_teal.contains("itxn_field GlobalNumByteSlice"));
    assert!(parent_teal.contains("itxn_field LocalNumUint"));
    assert!(parent_teal.contains("itxn_field LocalNumByteSlice"));
    assert!(parent_teal.contains("itxn_field ExtraProgramPages"));
    assert!(parent_teal.contains("itxn_field ClearStateProgramPages"));
    // Two create routes + named lookup create route => at least 2 pages per create route.
    let approval_page_fields = parent_teal
        .matches("itxn_field ApprovalProgramPages")
        .count();
    assert!(
        approval_page_fields >= 6,
        "expected multi-page ApprovalProgramPages fields for three create routes, got {approval_page_fields}"
    );
    // First page bytes (up to 4096) and second page bytes are embedded as byte constants.
    let first_page_hex = hex(&approval_bin[..16]);
    let second_page_hex = hex(&approval_bin[4096..4096 + 16.min(approval_bin.len() - 4096)]);
    assert!(
        parent_teal.contains(&first_page_hex),
        "expected child approval page 0 bytes in parent TEAL"
    );
    assert!(
        parent_teal.contains(&second_page_hex),
        "expected child approval page 1 bytes in parent TEAL"
    );
    // Clear program text/metadata was embedded too.
    assert!(
        parent_teal.contains(&hex(&clear_bin)),
        "expected child clear-state program bytes in parent TEAL"
    );
    // Metadata strings (methods/template vars/alias) appear via `child_metadata_strings`.
    assert!(parent_teal.contains(&hex(b"create(string)uint64")));
    assert!(parent_teal.contains(&hex(b"child")));

    // Template variable metadata and compile-time substitution:
    // default child ARC-56 records `GREETING` with its concrete `String` type (`string`); the
    // parent also embeds the `template_vars = { "GREETING": "hey" }` variant built by the macro.
    let child_arc56 =
        fs::read_to_string(child_artifact_dir.join("child_contract.arc56.json")).expect("child arc56");
    assert!(
        child_arc56.contains("\"templateVariables\"") && child_arc56.contains("\"GREETING\""),
        "expected child ARC-56 templateVariables metadata:\n{child_arc56}"
    );
    assert!(
        parent_teal.contains(&hex(b"GREETING:string")),
        "expected template variable metadata to be embedded in parent TEAL"
    );
    assert!(
        parent_teal.contains("gitxn 1 CreatedApplicationID"),
        "expected grouped Arc4Create receipt to read gitxn 1 CreatedApplicationID"
    );
    let variants_dir = target_dir.join("avm-template-variants/CHILD");
    let mut variant_approvals = Vec::new();
    if let Ok(entries) = fs::read_dir(&variants_dir) {
        for entry in entries.flatten() {
            let bin = entry.path().join("out/child_contract.approval.bin");
            if bin.is_file()
                && let Ok(bytes) = fs::read(bin)
            {
                variant_approvals.push(bytes);
            }
        }
    }
    let has_hey_variant = variant_approvals.iter().any(|bytes| {
        bytes.windows(3).any(|w| w == b"hey") && bytes.as_slice() != approval_bin.as_slice()
    });
    assert!(
        has_hey_variant,
        "expected cached template-variant child approval bytes containing `hey` under {}",
        variants_dir.display()
    );

    // Parent ARC-56 must still describe the parent contract's own methods/session schema.
    let parent_arc56 =
        fs::read_to_string(parent_out.join("parent_contract.arc56.json")).expect("parent arc56");
    for method in [
        "create_child",
        "create_child_expr",
        "create_child_by_name",
        "create_child_tmpl",
        "create_child_in_group",
        "lookup_child_selector",
        "child_metadata",
        "child_metadata_strings",
    ] {
        assert!(
            parent_arc56.contains(&format!("\"name\": \"{method}\"")),
            "missing parent method `{method}` in parent ARC-56"
        );
    }
}
