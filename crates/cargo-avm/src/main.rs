//! `cargo-avm`: CLI build driver wrapping `cargo` to compile `#![no_std]` Rust
//! smart contracts directly to Algorand AVM TEAL via `rustc_codegen_avm`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const DEFAULT_TOOLCHAIN: &str = "nightly-2026-12-27";

#[derive(Debug, Default)]
struct BuildArgs {
    manifest_path: Option<PathBuf>,
    target_spec: Option<PathBuf>,
    backend: Option<PathBuf>,
    toolchain: Option<String>,
    out_dir: Option<PathBuf>,
    debug: bool,
    offline: bool,
    extra_cargo_args: Vec<String>,
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    // Support invocation both as `cargo-avm build ...` and `cargo avm build ...`.
    let args = match raw_args.first().map(String::as_str) {
        Some("avm") => &raw_args[1..],
        _ => &raw_args[..],
    };

    match args.first().map(String::as_str) {
        Some("build") => match parse_build_args(&args[1..]) {
            Ok(build_args) => run_build(build_args),
            Err(msg) => {
                eprintln!("error: {msg}\n");
                print_usage();
                ExitCode::FAILURE
            }
        },
        Some("-h" | "--help" | "help") | None => {
            print_usage();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("error: unknown subcommand `{other}`\n");
            print_usage();
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    eprintln!(
        "\
cargo-avm — Compile #![no_std] Rust smart contracts to Algorand AVM TEAL

USAGE:
    cargo avm build [OPTIONS] [-- <EXTRA_CARGO_ARGS>...]

OPTIONS:
    --manifest-path <PATH>   Path to contract Cargo.toml
    --target-spec <PATH>     Path to avm-unknown-unknown.json
    --backend <PATH>         Path to librustc_codegen_avm.so (or .dylib)
    --toolchain <CHANNEL>    Nightly toolchain override (default: {DEFAULT_TOOLCHAIN})
    --out-dir <DIR>          Copy emitted .approval.teal / .clear.teal files into DIR
    --debug                  Use dev profile instead of release size-optimized profile
    --offline                Build offline using vendored rust-src library dependencies
    -h, --help               Print this help message"
    );
}

fn parse_build_args(args: &[String]) -> Result<BuildArgs, String> {
    let mut parsed = BuildArgs::default();
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "--manifest-path" => {
                i += 1;
                let val = args.get(i).ok_or("--manifest-path requires a value")?;
                parsed.manifest_path = Some(PathBuf::from(val));
            }
            "--target-spec" => {
                i += 1;
                let val = args.get(i).ok_or("--target-spec requires a value")?;
                parsed.target_spec = Some(PathBuf::from(val));
            }
            "--backend" => {
                i += 1;
                let val = args.get(i).ok_or("--backend requires a value")?;
                parsed.backend = Some(PathBuf::from(val));
            }
            "--toolchain" => {
                i += 1;
                let val = args.get(i).ok_or("--toolchain requires a value")?;
                parsed.toolchain = Some(val.clone());
            }
            "--out-dir" => {
                i += 1;
                let val = args.get(i).ok_or("--out-dir requires a value")?;
                parsed.out_dir = Some(PathBuf::from(val));
            }
            "--debug" => {
                parsed.debug = true;
            }
            "--offline" => {
                parsed.offline = true;
            }
            "--" => {
                parsed.extra_cargo_args.extend_from_slice(&args[i + 1..]);
                break;
            }
            other => {
                parsed.extra_cargo_args.push(other.to_string());
            }
        }
        i += 1;
    }

    Ok(parsed)
}

fn dylib_filename() -> &'static str {
    if cfg!(target_os = "macos") {
        "librustc_codegen_avm.dylib"
    } else if cfg!(target_os = "windows") {
        "rustc_codegen_avm.dll"
    } else {
        "librustc_codegen_avm.so"
    }
}

fn find_workspace_root() -> Option<PathBuf> {
    // Try walking upward from current_exe() and current_dir() to locate `targets/avm-unknown-unknown.json`.
    let mut roots = Vec::new();
    if let Ok(cwd) = env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        roots.push(dir.to_path_buf());
    }

    for start in roots {
        let mut cur = Some(start.as_path());
        while let Some(dir) = cur {
            if dir.join("targets/avm-unknown-unknown.json").exists() {
                return Some(dir.to_path_buf());
            }
            cur = dir.parent();
        }
    }
    None
}

fn resolve_target_spec(explicit: Option<&Path>, workspace_root: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        return fs::canonicalize(p)
            .map_err(|e| format!("failed to locate target spec `{}`: {e}", p.display()));
    }
    if let Ok(env_path) = env::var("AVM_TARGET_SPEC") {
        let p = PathBuf::from(env_path);
        return fs::canonicalize(&p)
            .map_err(|e| format!("failed to locate AVM_TARGET_SPEC `{}`: {e}", p.display()));
    }
    if let Some(root) = workspace_root {
        let candidate = root.join("targets/avm-unknown-unknown.json");
        if candidate.exists() {
            return fs::canonicalize(&candidate).map_err(|e| e.to_string());
        }
    }
    Err("could not locate `targets/avm-unknown-unknown.json`; pass --target-spec <PATH>".to_string())
}

fn resolve_backend(explicit: Option<&Path>, workspace_root: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        return fs::canonicalize(p)
            .map_err(|e| format!("failed to locate codegen backend `{}`: {e}", p.display()));
    }
    if let Ok(env_path) = env::var("AVM_CODEGEN_BACKEND") {
        let p = PathBuf::from(env_path);
        return fs::canonicalize(&p)
            .map_err(|e| format!("failed to locate AVM_CODEGEN_BACKEND `{}`: {e}", p.display()));
    }

    let lib = dylib_filename();
    let mut candidates = Vec::new();
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join(lib));
    }
    if let Some(root) = workspace_root {
        candidates.push(root.join("target/release").join(lib));
        candidates.push(root.join("target/debug").join(lib));
    }

    for candidate in candidates {
        if candidate.exists() {
            return fs::canonicalize(&candidate).map_err(|e| e.to_string());
        }
    }

    Err(format!(
        "could not locate `{lib}`; build `rustc_codegen_avm` first or pass --backend <PATH>"
    ))
}

fn resolve_toolchain(explicit: Option<&str>, workspace_root: Option<&Path>) -> String {
    if let Some(tc) = explicit {
        return tc.to_string();
    }
    if let Some(root) = workspace_root {
        let tc_file = root.join("rust-toolchain.toml");
        if let Ok(contents) = fs::read_to_string(&tc_file) {
            for line in contents.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("channel")
                    && let Some((_, rhs)) = rest.split_once('=')
                {
                    let channel = rhs.trim().trim_matches('"').trim_matches('\'');
                    if !channel.is_empty() {
                        return channel.to_string();
                    }
                }
            }
        }
    }
    DEFAULT_TOOLCHAIN.to_string()
}

fn resolve_rust_src_vendor(toolchain: &str) -> Option<PathBuf> {
    let output = Command::new("rustc")
        .env("RUSTUP_TOOLCHAIN", toolchain)
        .args(["--print", "sysroot"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let sysroot = String::from_utf8(output.stdout).ok()?;
    let vendor = PathBuf::from(sysroot.trim()).join("lib/rustlib/src/rust/library/vendor");
    vendor.is_dir().then_some(vendor)
}

fn run_build(args: BuildArgs) -> ExitCode {
    let workspace_root = find_workspace_root();

    let target_spec = match resolve_target_spec(args.target_spec.as_deref(), workspace_root.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let backend = match resolve_backend(args.backend.as_deref(), workspace_root.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let toolchain = resolve_toolchain(args.toolchain.as_deref(), workspace_root.as_deref());

    let mut rustflags = format!(
        "-Z codegen-backend={} -Z always-encode-mir -Z unstable-options",
        backend.display()
    );
    if !args.debug {
        // `opt-level="z"` sets `OptLevel::SizeMin`, which disables rustc's MIR inliner
        // by default (assuming LLVM will inline later). Since `rustc_codegen_avm` lowers
        // directly from MIR, explicitly enable MIR inlining in release builds, but keep
        // `#[inline(always)]`/`#[inline]` wrappers (e.g. constant-index `txna` accessors)
        // inlineable while leaving unannotated ordinary helpers as calls for Puya's
        // size-based inliner.
        rustflags.push_str(
            " -Z inline-mir=yes -Z inline-mir-threshold=5 \
             -Z inline-mir-forwarder-threshold=15 -Z inline-mir-hint-threshold=100 \
             -Z cross-crate-inline-threshold=20",
        );
    }
    if let Ok(existing) = env::var("RUSTFLAGS")
        && !existing.trim().is_empty()
    {
        rustflags.push(' ');
        rustflags.push_str(&existing);
    }

    let mut cmd = Command::new("cargo");
    // Override any outer RUSTUP_TOOLCHAIN (e.g. stable) with the pinned nightly.
    cmd.env("RUSTUP_TOOLCHAIN", &toolchain);
    cmd.env("RUSTFLAGS", &rustflags);

    cmd.arg("build");
    cmd.arg("--target").arg(&target_spec);
    cmd.arg("-Z").arg("build-std=core");
    cmd.arg("-Z").arg("json-target-spec");

    if let Some(manifest) = &args.manifest_path {
        cmd.arg("--manifest-path").arg(manifest);
    }

    if !args.debug {
        cmd.arg("--release");
        cmd.arg("--config").arg("profile.release.opt-level=\"z\"");
        cmd.arg("--config").arg("profile.release.lto=\"fat\"");
        cmd.arg("--config").arg("profile.release.codegen-units=1");
        cmd.arg("--config").arg("profile.release.panic=\"abort\"");
    }

    if args.offline {
        cmd.arg("--offline");
        if let Some(vendor_dir) = resolve_rust_src_vendor(&toolchain) {
            cmd.arg("--config")
                .arg("source.crates-io.replace-with=\"vendored-sources\"");
            cmd.arg("--config").arg(format!(
                "source.vendored-sources.directory=\"{}\"",
                vendor_dir.display()
            ));
        }
    }

    for extra in &args.extra_cargo_args {
        cmd.arg(extra);
    }

    let status = match cmd.status() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: failed to invoke cargo: {e}");
            return ExitCode::FAILURE;
        }
    };

    if !status.success() {
        return ExitCode::from(status.code().unwrap_or(1) as u8);
    }

    // Copy generated `.approval.teal` / `.clear.teal` artifacts from Cargo's build-dir
    // up into `target/<target>/<profile>/` and (if requested) `--out-dir`.
    if let Err(e) = collect_teal_outputs(&args, &target_spec) {
        eprintln!("warning: could not collect TEAL artifacts: {e}");
    }

    ExitCode::SUCCESS
}

fn collect_teal_outputs(args: &BuildArgs, target_spec: &Path) -> Result<(), String> {
    let manifest_dir = match &args.manifest_path {
        Some(m) => {
            let abs = fs::canonicalize(m).unwrap_or_else(|_| m.to_path_buf());
            abs.parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
        }
        None => env::current_dir().map_err(|e| e.to_string())?,
    };

    let target_root = match env::var_os("CARGO_TARGET_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => manifest_dir.join("target"),
    };
    let target_stem = target_spec
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("avm-unknown-unknown");
    let profile_dir = if args.debug { "debug" } else { "release" };
    let target_profile_dir = target_root.join(target_stem).join(profile_dir);

    // Search Cargo's nested `build/` and `deps/` directories first so we never
    // overwrite a freshly compiled artifact with an older top-level copy.
    let mut found = Vec::new();
    for subdir in ["build", "deps"] {
        let sub = target_profile_dir.join(subdir);
        if sub.is_dir() {
            find_teal_artifacts(&sub, &mut found);
        }
    }
    if found.is_empty() {
        find_teal_artifacts(&target_profile_dir, &mut found);
    }

    if let Some(out_dir) = &args.out_dir {
        fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    }

    for src in found {
        let Some(file_name) = src.file_name() else {
            continue;
        };
        let top_dest = target_profile_dir.join(file_name);
        if src != top_dest {
            fs::copy(&src, &top_dest).map_err(|e| e.to_string())?;
        }
        if let Some(out_dir) = &args.out_dir {
            let dest = out_dir.join(file_name);
            if src != dest {
                fs::copy(&src, &dest).map_err(|e| e.to_string())?;
            }
        }
    }

    Ok(())
}

fn find_teal_artifacts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            find_teal_artifacts(&path, out);
        } else if let Some(name) = path.file_name().and_then(|s| s.to_str())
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
