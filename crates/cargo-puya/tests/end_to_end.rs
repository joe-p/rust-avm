use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn compiles_hello_arith_release_and_debug_to_valid_teal() {
    let root = workspace_root();
    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let manifest = root.join("examples/hello_arith/Cargo.toml");

    // Ensure backend dylib is built (same profile directory as `cargo-puya`).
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
        "expected codegen backend at {} — build workspace first",
        backend.display()
    );

    // Invalidate `hello_arith` build fingerprints (keeping `core` cached) so the test
    // always compiles against the freshly built `rustc_codegen_puya` dylib.
    let example_target = root.join("examples/hello_arith/target/puya-unknown-unknown");
    for mode in ["release", "debug"] {
        let profile = example_target.join(mode);
        let _ = fs::remove_dir_all(profile.join("build/hello_arith"));
        let _ = fs::remove_file(profile.join("hello_arith.approval.teal"));
        if let Ok(entries) = fs::read_dir(profile.join(".fingerprint")) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && name.starts_with("hello_arith-")
                {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
    }

    // 1. Release size-optimized build
    let release_out = root.join("target/test-out/hello_arith_release");
    let _ = fs::remove_dir_all(&release_out);

    let status = Command::new(cargo_puya)
        .args(["build", "--offline", "--manifest-path"])
        .arg(&manifest)
        .arg("--backend")
        .arg(&backend)
        .arg("--out-dir")
        .arg(&release_out)
        .status()
        .expect("run cargo-puya build (release)");
    assert!(status.success(), "cargo-puya release build failed");

    let release_teal = fs::read_to_string(release_out.join("hello_arith.approval.teal"))
        .expect("read release approval.teal");
    assert!(release_teal.starts_with("#pragma version 11\n"));
    assert!(release_teal.contains("main:\n"));
    assert!(release_teal.contains("    callsub compute_0\n"));
    assert!(release_teal.contains("    return\n"));
    assert!(release_teal.contains("compute_0:\n    proto 2 1\n"));
    assert!(release_teal.contains("    +\n"));
    assert!(release_teal.contains("    *\n"));
    assert!(release_teal.contains("    -\n"));
    assert!(release_teal.contains("    retsub\n"));

    // 2. Debug build (exercises overflow-checked arithmetic & Assert terminators)
    let debug_out = root.join("target/test-out/hello_arith_debug");
    let _ = fs::remove_dir_all(&debug_out);

    let status = Command::new(cargo_puya)
        .args(["build", "--offline", "--debug", "--manifest-path"])
        .arg(&manifest)
        .arg("--backend")
        .arg(&backend)
        .arg("--out-dir")
        .arg(&debug_out)
        .status()
        .expect("run cargo-puya build (debug)");
    assert!(status.success(), "cargo-puya debug build failed");

    let debug_teal = fs::read_to_string(debug_out.join("hello_arith.approval.teal"))
        .expect("read debug approval.teal");
    assert!(debug_teal.starts_with("#pragma version 11\n"));
    assert!(debug_teal.contains("main:\n"));
    assert!(debug_teal.contains("compute_0:\n    proto 2 1\n"));
    assert!(debug_teal.contains("    +\n"));
    assert!(debug_teal.contains("    *\n"));
    assert!(debug_teal.contains("    -\n"));
}
