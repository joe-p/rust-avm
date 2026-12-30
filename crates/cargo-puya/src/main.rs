//! `cargo-puya`: CLI build driver wrapping `cargo` to compile `#![no_std]` Rust
//! smart contracts directly to Algorand AVM TEAL via `rustc_codegen_puya`.

mod artifacts;
mod manifest;

use std::collections::HashMap;
use std::env;
use std::fs;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use artifacts::{
    BuiltContract, collect_built_contract, invalidate_crate_cache, stage_child,
};
use manifest::{ContractManifest, parse_manifest, parse_manifest_optional};

const DEFAULT_TOOLCHAIN: &str = "nightly-2026-12-27";

#[derive(Debug, Default, Clone)]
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

#[derive(Debug, Clone)]
struct ResolvedBuild {
    target_spec: PathBuf,
    backend: PathBuf,
    toolchain: String,
    rustflags: String,
    target_stem: String,
}

#[derive(Debug)]
enum BuildError {
    Message(String),
    Exit(i32),
}

impl From<String> for BuildError {
    fn from(value: String) -> Self {
        BuildError::Message(value)
    }
}

#[derive(Clone, Debug)]
struct StackFrame {
    manifest_path: PathBuf,
    label: String,
    incoming_alias: Option<String>,
}

struct Builder<'a> {
    args: &'a BuildArgs,
    resolved: &'a ResolvedBuild,
    target_root: PathBuf,
    profile_dir: PathBuf,
    artifact_root: PathBuf,
    stack: Vec<StackFrame>,
    completed: HashMap<PathBuf, BuiltContract>,
    backend_changed: bool,
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    // Support invocation both as `cargo-puya build ...` and `cargo puya build ...`.
    let args = match raw_args.first().map(String::as_str) {
        Some("puya") => &raw_args[1..],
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
cargo-puya — Compile #![no_std] Rust smart contracts to Algorand AVM TEAL

USAGE:
    cargo puya build [OPTIONS] [-- <EXTRA_CARGO_ARGS>...]

OPTIONS:
    --manifest-path <PATH>   Path to contract Cargo.toml
    --target-spec <PATH>     Path to puya-unknown-unknown.json
    --backend <PATH>         Path to librustc_codegen_puya.so (or .dylib)
    --toolchain <CHANNEL>    Nightly toolchain override (default: {DEFAULT_TOOLCHAIN})
    --out-dir <DIR>          Copy emitted .approval.teal / .clear.teal files into DIR
    --debug                  Use dev profile instead of release size-optimized profile
    --offline                Build offline using vendored rust-src library dependencies
    -h, --help               Print this help message

CHILD CONTRACTS:
    Declare child contracts in the parent Cargo.toml:

        [package.metadata.puya.child_contracts]
        alias = \"../relative/path/to/child\"

    `cargo-puya` builds children first, stages their artifacts under
    `<CARGO_TARGET_DIR>/<target-stem>/<profile>/puya-children/<alias>/`, and exposes
    deterministic `PUYA_CHILD_<ALIAS>_*` environment variables to the parent build.
    See crates/cargo-puya/CHILD_ARTIFACTS.md for the full artifact contract."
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
        "librustc_codegen_puya.dylib"
    } else if cfg!(target_os = "windows") {
        "rustc_codegen_puya.dll"
    } else {
        "librustc_codegen_puya.so"
    }
}

fn find_workspace_root() -> Option<PathBuf> {
    // Try walking upward from current_exe() and current_dir() to locate `targets/puya-unknown-unknown.json`.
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
            if dir.join("targets/puya-unknown-unknown.json").exists() {
                return Some(dir.to_path_buf());
            }
            cur = dir.parent();
        }
    }
    None
}

fn resolve_target_spec(
    explicit: Option<&Path>,
    workspace_root: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        return fs::canonicalize(p)
            .map_err(|e| format!("failed to locate target spec `{}`: {e}", p.display()));
    }
    if let Ok(env_path) = env::var("PUYA_TARGET_SPEC") {
        let p = PathBuf::from(env_path);
        return fs::canonicalize(&p)
            .map_err(|e| format!("failed to locate PUYA_TARGET_SPEC `{}`: {e}", p.display()));
    }
    if let Some(root) = workspace_root {
        let candidate = root.join("targets/puya-unknown-unknown.json");
        if candidate.exists() {
            return fs::canonicalize(&candidate).map_err(|e| e.to_string());
        }
    }
    Err("could not locate `targets/puya-unknown-unknown.json`; pass --target-spec <PATH>".to_string())
}

fn resolve_backend(
    explicit: Option<&Path>,
    workspace_root: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        return fs::canonicalize(p)
            .map_err(|e| format!("failed to locate codegen backend `{}`: {e}", p.display()));
    }
    if let Ok(env_path) = env::var("PUYA_CODEGEN_BACKEND") {
        let p = PathBuf::from(env_path);
        return fs::canonicalize(&p)
            .map_err(|e| format!("failed to locate PUYA_CODEGEN_BACKEND `{}`: {e}", p.display()));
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
        "could not locate `{lib}`; build `rustc_codegen_puya` first or pass --backend <PATH>"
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

fn resolve_build(args: &BuildArgs, workspace_root: Option<&Path>) -> Result<ResolvedBuild, String> {
    let target_spec = resolve_target_spec(args.target_spec.as_deref(), workspace_root)?;
    let backend = resolve_backend(args.backend.as_deref(), workspace_root)?;
    let toolchain = resolve_toolchain(args.toolchain.as_deref(), workspace_root);

    let mut rustflags = format!(
        "-Z codegen-backend={} -Z always-encode-mir -Z unstable-options",
        backend.display()
    );
    if !args.debug {
        // `opt-level="z"` sets `OptLevel::SizeMin`, which disables rustc's MIR inliner
        // by default (assuming LLVM will inline later). Since `rustc_codegen_puya` lowers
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

    let target_stem = target_spec
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("puya-unknown-unknown")
        .to_string();

    Ok(ResolvedBuild {
        target_spec,
        backend,
        toolchain,
        rustflags,
        target_stem,
    })
}

fn run_build(args: BuildArgs) -> ExitCode {
    let workspace_root = find_workspace_root();
    let resolved = match resolve_build(&args, workspace_root.as_deref()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let manifest_path = match &args.manifest_path {
        Some(m) => fs::canonicalize(m).unwrap_or_else(|_| m.clone()),
        None => match env::current_dir() {
            Ok(cwd) => {
                let candidate = cwd.join("Cargo.toml");
                fs::canonicalize(&candidate).unwrap_or(candidate)
            }
            Err(e) => {
                eprintln!("error: could not determine current directory: {e}");
                return ExitCode::FAILURE;
            }
        },
    };

    let manifest_dir = manifest_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let target_root = match env::var_os("CARGO_TARGET_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => manifest_dir.join("target"),
    };
    let profile = if args.debug { "debug" } else { "release" };
    let profile_dir = target_root.join(&resolved.target_stem).join(profile);
    let artifact_root = profile_dir.join("puya-children");

    // Serialize `cargo-puya` invocations sharing the same target profile so backend-stamp
    // invalidation and child artifact directory replacement cannot race across processes.
    let _profile_lock = match acquire_profile_lock(&profile_dir) {
        Ok(lock) => lock,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let backend_changed = match sync_backend_stamp(&profile_dir, &resolved.backend) {
        Ok(changed) => changed,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let parsed_manifest = match parse_manifest_optional(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut builder = Builder {
        args: &args,
        resolved: &resolved,
        target_root,
        profile_dir: profile_dir.clone(),
        artifact_root,
        stack: Vec::new(),
        completed: HashMap::new(),
        backend_changed,
    };

    match parsed_manifest {
        Some(_) => match builder.build_contract(&manifest_path, None) {
            Ok(built) => {
                if let Err(e) = copy_top_level_artifacts(&built, &profile_dir, args.out_dir.as_deref())
                {
                    eprintln!("error: could not write TEAL artifacts: {e}");
                    return ExitCode::FAILURE;
                }
                ExitCode::SUCCESS
            }
            Err(BuildError::Message(msg)) => {
                eprintln!("error: {msg}");
                ExitCode::FAILURE
            }
            Err(BuildError::Exit(code)) => ExitCode::from(code.clamp(1, 255) as u8),
        },
        None => {
            // Workspace-only manifest (e.g. the parity workspace): build the workspace
            // directly and collect any emitted artifacts beneath the target profile dir.
            let env_vars = Vec::new();
            match builder.run_cargo(&manifest_path, &env_vars) {
                Ok(()) => {}
                Err(BuildError::Message(msg)) => {
                    eprintln!("error: {msg}");
                    return ExitCode::FAILURE;
                }
                Err(BuildError::Exit(code)) => return ExitCode::from(code.clamp(1, 255) as u8),
            }
            if let Err(e) = collect_teal_outputs(&args, &resolved.target_spec) {
                eprintln!("warning: could not collect TEAL artifacts: {e}");
            }
            ExitCode::SUCCESS
        }
    }
}

impl Builder<'_> {
    fn build_contract(
        &mut self,
        manifest_path: &Path,
        incoming_alias: Option<&str>,
    ) -> Result<BuiltContract, BuildError> {
        let canonical = fs::canonicalize(manifest_path).map_err(|e| {
            BuildError::Message(format!(
                "failed to locate contract manifest `{}`: {e}",
                manifest_path.display()
            ))
        })?;

        if let Some(idx) = self.stack.iter().position(|f| f.manifest_path == canonical) {
            let mut chain = String::new();
            let first = &self.stack[idx];
            chain.push_str(&format!(
                "  {} (`{}`)\n",
                first.label,
                first.manifest_path.display()
            ));
            for frame in &self.stack[idx + 1..] {
                let edge = frame.incoming_alias.as_deref().unwrap_or("?");
                chain.push_str(&format!(
                    "    -> {}: {} (`{}`)\n",
                    edge,
                    frame.label,
                    frame.manifest_path.display()
                ));
            }
            let closing_edge = incoming_alias.unwrap_or("?");
            chain.push_str(&format!(
                "    -> {}: {} (`{}`) [repeats]\n",
                closing_edge,
                first.label,
                canonical.display()
            ));
            return Err(BuildError::Message(format!(
                "dependency cycle detected in child contracts:\n{chain}\
                 Break the cycle by removing one `[package.metadata.puya.child_contracts]` entry."
            )));
        }

        if let Some(done) = self.completed.get(&canonical) {
            return Ok(done.clone());
        }

        let manifest: ContractManifest = parse_manifest(&canonical)?;
        let label = manifest.package_name.clone();
        self.stack.push(StackFrame {
            manifest_path: canonical.clone(),
            label,
            incoming_alias: incoming_alias.map(str::to_string),
        });

        let result = self.build_contract_inner(&canonical, &manifest);
        self.stack.pop();
        match result {
            Ok(built) => {
                self.completed.insert(canonical, built.clone());
                Ok(built)
            }
            Err(err) => Err(err),
        }
    }

    fn build_contract_inner(
        &mut self,
        canonical_manifest: &Path,
        manifest: &ContractManifest,
    ) -> Result<BuiltContract, BuildError> {
        let mut child_changed = false;
        let mut child_env = Vec::new();
        let mut aliases = Vec::new();

        for spec in &manifest.children {
            if !spec.manifest_path.is_file() {
                return Err(BuildError::Message(format!(
                    "child contract `{}` declared in `{}` has no Cargo.toml at `{}` \
                     (declared path: `{}`).\n\
                     Check `[package.metadata.puya.child_contracts]` in the parent manifest.",
                    spec.alias,
                    canonical_manifest.display(),
                    spec.manifest_path.display(),
                    spec.relative_path
                )));
            }
            let built = self
                .build_contract(&spec.manifest_path, Some(&spec.alias))
                .map_err(|err| match err {
                    BuildError::Message(msg) if msg.starts_with("dependency cycle detected") => {
                        BuildError::Message(msg)
                    }
                    BuildError::Message(msg) => BuildError::Message(format!(
                        "failed to build child contract `{}` declared in `{}`:\n{msg}",
                        spec.alias,
                        canonical_manifest.display()
                    )),
                    BuildError::Exit(code) => {
                        eprintln!(
                            "error: failed to build child contract `{}` declared in `{}`",
                            spec.alias,
                            canonical_manifest.display()
                        );
                        BuildError::Exit(code)
                    }
                })?;
            let env_component = manifest.env_prefix(&spec.alias)?;
            let staged = stage_child(
                &self.artifact_root,
                &spec.alias,
                &env_component,
                &built,
                &spec.manifest_path,
            )
            .map_err(|msg| {
                BuildError::Message(format!(
                    "failed to stage child contract `{}` from `{}`: {msg}",
                    spec.alias,
                    spec.manifest_path.display()
                ))
            })?;
            if staged.changed {
                child_changed = true;
            }
            aliases.push(spec.alias.clone());
            child_env.extend(staged.env);
            let _ = staged.dir;
        }

        if !manifest.children.is_empty() {
            let root = fs::canonicalize(&self.artifact_root)
                .unwrap_or_else(|_| self.artifact_root.clone());
            child_env.push((
                "PUYA_CHILD_ARTIFACT_ROOT".to_string(),
                root.display().to_string(),
            ));
            child_env.push(("PUYA_CHILD_ALIASES".to_string(), aliases.join(",")));
        }

        if self.backend_changed || child_changed {
            invalidate_crate_cache(
                &self.profile_dir,
                &[&manifest.package_name, &manifest.crate_name],
            );
        }

        match self.run_cargo(canonical_manifest, &child_env) {
            Ok(()) => {}
            Err(BuildError::Message(msg)) => return Err(BuildError::Message(msg)),
            Err(BuildError::Exit(code)) => return Err(BuildError::Exit(code)),
        }

        let built = collect_built_contract(
            &self.profile_dir,
            &manifest.package_name,
            &manifest.crate_name,
        )
        .map_err(|msg| {
            BuildError::Message(format!(
                "{msg}\n  while building contract `{}` from `{}`",
                manifest.package_name,
                canonical_manifest.display()
            ))
        })?;
        Ok(built)
    }

    fn run_cargo(
        &self,
        manifest_path: &Path,
        child_env: &[(String, String)],
    ) -> Result<(), BuildError> {
        let args = self.args;
        let mut cmd = Command::new("cargo");
        // Override any outer RUSTUP_TOOLCHAIN (e.g. stable) with the pinned nightly.
        cmd.env("RUSTUP_TOOLCHAIN", &self.resolved.toolchain);
        cmd.env("RUSTFLAGS", &self.resolved.rustflags);
        cmd.env("CARGO_TARGET_DIR", &self.target_root);

        // Never leak child artifact variables from an outer environment/build.
        let inherited: Vec<std::ffi::OsString> = env::vars_os()
            .filter_map(|(k, _)| {
                k.to_str()
                    .is_some_and(|s| s.starts_with("PUYA_CHILD_"))
                    .then_some(k)
            })
            .collect();
        for key in inherited {
            cmd.env_remove(key);
        }
        for (key, value) in child_env {
            cmd.env(key, value);
        }

        // Export build context for proc-macros (e.g. `compile_contract!` template variants).
        if let Ok(exe) = env::current_exe() {
            cmd.env("PUYA_CARGO_PUYA_BIN", exe);
        }
        cmd.env("PUYA_BUILD_BACKEND", &self.resolved.backend);
        cmd.env("PUYA_BUILD_TARGET_SPEC", &self.resolved.target_spec);
        cmd.env("PUYA_BUILD_TOOLCHAIN", &self.resolved.toolchain);
        cmd.env("PUYA_BUILD_DEBUG", if args.debug { "1" } else { "0" });
        cmd.env("PUYA_BUILD_OFFLINE", if args.offline { "1" } else { "0" });
        cmd.env("PUYA_BUILD_TARGET_ROOT", &self.target_root);

        cmd.arg("build");
        cmd.arg("--target").arg(&self.resolved.target_spec);
        cmd.arg("-Z").arg("build-std=core");
        cmd.arg("-Z").arg("json-target-spec");
        cmd.arg("--manifest-path").arg(manifest_path);

        if !args.debug {
            cmd.arg("--release");
            cmd.arg("--config").arg("profile.release.opt-level=\"z\"");
            cmd.arg("--config").arg("profile.release.lto=\"fat\"");
            cmd.arg("--config").arg("profile.release.codegen-units=1");
            cmd.arg("--config").arg("profile.release.panic=\"abort\"");
        }

        if args.offline {
            cmd.arg("--offline");
            if let Some(vendor_dir) = resolve_rust_src_vendor(&self.resolved.toolchain) {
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
                return Err(BuildError::Message(format!(
                    "failed to invoke cargo for `{}`: {e}",
                    manifest_path.display()
                )));
            }
        };

        if status.success() {
            Ok(())
        } else {
            Err(BuildError::Exit(status.code().unwrap_or(1)))
        }
    }
}

fn acquire_profile_lock(profile_dir: &Path) -> Result<fs::File, String> {
    fs::create_dir_all(profile_dir)
        .map_err(|e| format!("failed to create `{}`: {e}", profile_dir.display()))?;
    let lock_path = profile_dir.join(".cargo_puya_lock");
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock_path)
        .map_err(|e| format!("failed to open build lock `{}`: {e}", lock_path.display()))?;
    file.lock()
        .map_err(|e| format!("failed to acquire build lock `{}`: {e}", lock_path.display()))?;
    Ok(file)
}

/// Computes a backend identity stamp and invalidates cached workspace crates when the
/// codegen backend changed (matching the parity/snapshot harness rules in AGENTS.md).
fn sync_backend_stamp(profile_dir: &Path, backend: &Path) -> Result<bool, String> {
    let meta = fs::metadata(backend)
        .map_err(|e| format!("failed to stat codegen backend `{}`: {e}", backend.display()))?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| format!("{}:{}", d.as_secs(), d.subsec_nanos()))
        .unwrap_or_default();
    let identity = format!(
        "{}:len={}:mtime={modified}",
        backend.display(),
        meta.len()
    );
    let stamp_path = profile_dir.join(".puya_backend_stamp");
    let prev = fs::read_to_string(&stamp_path).unwrap_or_default();
    if prev.trim() == identity {
        return Ok(false);
    }
    fs::create_dir_all(profile_dir)
        .map_err(|e| format!("failed to create `{}`: {e}", profile_dir.display()))?;
    // Backend changes affect cross-crate metadata/MIR as well as contract lowering.
    invalidate_crate_cache(
        profile_dir,
        &["puya_sdk", "puya-sdk", "puya_macros", "puya-macros"],
    );
    fs::write(&stamp_path, format!("{identity}\n"))
        .map_err(|e| format!("failed to write `{}`: {e}", stamp_path.display()))?;
    Ok(true)
}

fn copy_top_level_artifacts(
    built: &BuiltContract,
    profile_dir: &Path,
    out_dir: Option<&Path>,
) -> Result<(), String> {
    if let Some(out_dir) = out_dir {
        fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    }
    // Remove stale top-level/out-dir artifacts for this crate (e.g. a clear program
    // that was removed from source) before copying the fresh set.
    for suffix in artifacts::ARTIFACT_SUFFIXES {
        let name = format!("{}.{suffix}", built.crate_name);
        let _ = fs::remove_file(profile_dir.join(&name));
        if let Some(out_dir) = out_dir {
            let _ = fs::remove_file(out_dir.join(&name));
        }
    }
    for (name, bytes) in &built.files {
        let top_dest = profile_dir.join(name);
        fs::write(&top_dest, bytes).map_err(|e| {
            format!(
                "failed to write artifact `{}`: {e}",
                top_dest.display()
            )
        })?;
        if let Some(out_dir) = out_dir {
            let dest = out_dir.join(name);
            fs::write(&dest, bytes).map_err(|e| {
                format!("failed to write artifact `{}`: {e}", dest.display())
            })?;
        }
    }
    Ok(())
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
        .unwrap_or("puya-unknown-unknown");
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
            if path.file_name().and_then(|n| n.to_str()) == Some("puya-children") {
                continue;
            }
            find_teal_artifacts(&path, out);
        } else if let Some(name) = path.file_name().and_then(|s| s.to_str())
            && (name.ends_with(".approval.teal")
                || name.ends_with(".approval.teal.map")
                || name.ends_with(".approval.bin")
                || name.ends_with(".clear.teal")
                || name.ends_with(".clear.teal.map")
                || name.ends_with(".clear.bin")
                || name.ends_with(".lsig.teal")
                || name.ends_with(".lsig.teal.map")
                || name.ends_with(".lsig.bin")
                || name.ends_with(".arc56.json"))
        {
            out.push(path);
        }
    }
}
