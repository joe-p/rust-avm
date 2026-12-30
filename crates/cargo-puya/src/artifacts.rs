//! Child-contract artifact collection, staging, content hashing, and environment export.
//!
//! # Artifact layout (stable contract with Phase 5B / SDK macros)
//!
//! For a child declared as `alias = "path/to/child"` in the parent manifest's
//! `[package.metadata.puya.child_contracts]` table, `cargo-puya` builds the child first and
//! stages these files under:
//!
//! ```text
//! <CARGO_TARGET_DIR>/<target-stem>/<profile>/puya-children/<alias>/
//! ```
//!
//! where `<profile>` is `release` (default) or `debug` (`--debug`), and `<target-stem>` is
//! the file stem of the target spec (`puya-unknown-unknown`).
//!
//! Files (using the child crate/lib name `<crate>`):
//! - `<crate>.approval.teal`, `<crate>.approval.teal.map`, `<crate>.approval.bin`
//! - `<crate>.clear.teal`, `<crate>.clear.teal.map`, `<crate>.clear.bin` (optional)
//! - `<crate>.lsig.teal`, `<crate>.lsig.teal.map`, `<crate>.lsig.bin` (LogicSig children)
//! - `<crate>.arc56.json` (optional contract metadata/schema/methods/template vars)
//! - `artifact.json` (versioned manifest listing file names, byte sizes, and content hash)
//! - `.artifact.stamp` (content hash used for parent invalidation)
//!
//! Environment variables visible to the parent contract compilation:
//! - `PUYA_CHILD_ARTIFACT_ROOT` — absolute path to the `puya-children` root
//! - `PUYA_CHILD_ALIASES` — comma-separated aliases (declaration order)
//! - `PUYA_CHILD_<ALIAS>_DIR` — absolute path to the child artifact directory
//! - `PUYA_CHILD_<ALIAS>_CRATE` — child crate/lib name
//! - `PUYA_CHILD_<ALIAS>_ALIAS` — original alias
//! - `PUYA_CHILD_<ALIAS>_APPROVAL_BIN` / `_CLEAR_BIN` / `_LOGICSIG_BIN` / `_ARC56`
//!   / `_ARTIFACT_JSON` — absolute file paths when present
//!
//! `<ALIAS>` is the alias uppercased with `-` and other separators replaced by `_`.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const ARTIFACT_SUFFIXES: &[&str] = &[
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
];

#[derive(Clone, Debug)]
pub struct BuiltContract {
    pub package_name: String,
    pub crate_name: String,
    /// Map of artifact file name (`<crate>.<suffix>`) to file bytes.
    pub files: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct StagedChild {
    pub dir: PathBuf,
    pub changed: bool,
    pub env: Vec<(String, String)>,
}

/// Returns the artifact suffix if `file_name` is a known compiled contract artifact.
pub fn artifact_suffix(file_name: &str) -> Option<&'static str> {
    ARTIFACT_SUFFIXES
        .iter()
        .copied()
        .find(|suffix| file_name.ends_with(&format!(".{suffix}")))
}

fn is_artifact_for_crate(file_name: &str, crate_name: &str) -> bool {
    let Some(suffix) = artifact_suffix(file_name) else {
        return false;
    };
    file_name == format!("{crate_name}.{suffix}")
}

/// Collects the freshly compiled artifacts for `crate_name` from Cargo's nested build
/// directories under `profile_dir`. If multiple hashes exist, the newest mtime wins.
pub fn collect_contract_artifacts(
    profile_dir: &Path,
    crate_name: &str,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut newest: BTreeMap<String, (std::time::SystemTime, PathBuf)> = BTreeMap::new();
    for subdir in ["build", "deps"] {
        let root = profile_dir.join(subdir);
        if root.is_dir() {
            find_newest_crate_artifacts(&root, crate_name, &mut newest);
        }
    }
    let mut out = BTreeMap::new();
    for (name, (_, path)) in newest {
        let bytes = fs::read(&path)
            .map_err(|e| format!("failed to read compiled artifact `{}`: {e}", path.display()))?;
        out.insert(name, bytes);
    }
    Ok(out)
}

fn find_newest_crate_artifacts(
    dir: &Path,
    crate_name: &str,
    out: &mut BTreeMap<String, (std::time::SystemTime, PathBuf)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            // Never descend into staged child artifacts or unrelated target scratch dirs.
            if path.file_name().and_then(|n| n.to_str()) == Some("puya-children") {
                continue;
            }
            find_newest_crate_artifacts(&path, crate_name, out);
        } else if let Some(name) = path.file_name().and_then(|s| s.to_str())
            && is_artifact_for_crate(name, crate_name)
        {
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            let replace = match out.get(name) {
                Some((prev_mtime, _)) => mtime > *prev_mtime,
                None => true,
            };
            if replace {
                out.insert(name.to_string(), (mtime, path));
            }
        }
    }
}

/// Collects another contract's artifacts as an in-memory map, validating that a compiled
/// program binary exists.
pub fn collect_built_contract(
    profile_dir: &Path,
    package_name: &str,
    crate_name: &str,
) -> Result<BuiltContract, String> {
    let files = collect_contract_artifacts(profile_dir, crate_name)?;
    let has_approval = files.contains_key(&format!("{crate_name}.approval.teal"));
    let has_lsig = files.contains_key(&format!("{crate_name}.lsig.teal"));
    if !has_approval && !has_lsig {
        return Err(format!(
            "contract crate `{package_name}` (crate `{crate_name}`) produced no compiled program artifact; \
             expected `{crate_name}.approval.teal` or `{crate_name}.lsig.teal` under `{}`.\n\
             Ensure the crate defines a `#[contract]` approval entry or a `#[logicsig]` entry.",
            profile_dir.display()
        ));
    }
    let bin_name = if has_approval {
        format!("{crate_name}.approval.bin")
    } else {
        format!("{crate_name}.lsig.bin")
    };
    if !files.contains_key(&bin_name) {
        return Err(format!(
            "contract crate `{package_name}` is missing assembled bytecode artifact `{bin_name}` under `{}`.\n\
             Rebuild `rustc_codegen_puya` so it emits `.approval.bin` / `.clear.bin` / `.lsig.bin` artifacts.",
            profile_dir.display()
        ));
    }
    Ok(BuiltContract {
        package_name: package_name.to_string(),
        crate_name: crate_name.to_string(),
        files,
    })
}

/// Stages a child contract's artifacts into a deterministic directory and computes
/// environment variables for the parent build.
pub fn stage_child(
    artifact_root: &Path,
    alias: &str,
    env_component: &str,
    built: &BuiltContract,
    manifest_path: &Path,
) -> Result<StagedChild, String> {
    fs::create_dir_all(artifact_root)
        .map_err(|e| format!("failed to create artifact root `{}`: {e}", artifact_root.display()))?;

    let final_dir = artifact_root.join(alias);
    let files = &built.files;
    let content_hash = content_hash(files);
    let stamp_path = final_dir.join(".artifact.stamp");
    let previous_hash = fs::read_to_string(&stamp_path)
        .ok()
        .map(|s| s.trim().to_string());

    let up_to_date = previous_hash.as_deref() == Some(content_hash.as_str())
        && files.keys().all(|name| final_dir.join(name).is_file())
        && final_dir.join("artifact.json").is_file();

    let changed = !up_to_date;

    if changed {
        let tmp_dir = artifact_root.join(format!(".{alias}.tmp.{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).map_err(|e| {
            format!(
                "failed to create temporary child artifact dir `{}`: {e}",
                tmp_dir.display()
            )
        })?;
        for (name, bytes) in files {
            let path = tmp_dir.join(name);
            fs::write(&path, bytes)
                .map_err(|e| format!("failed to write child artifact `{}`: {e}", path.display()))?;
        }
        let artifact_json = render_artifact_json(
            alias,
            env_component,
            built,
            manifest_path,
            &content_hash,
        );
        fs::write(tmp_dir.join("artifact.json"), artifact_json).map_err(|e| {
            format!(
                "failed to write child artifact manifest `{}`: {e}",
                tmp_dir.join("artifact.json").display()
            )
        })?;
        if final_dir.exists() {
            fs::remove_dir_all(&final_dir).map_err(|e| {
                format!(
                    "failed to replace old child artifact dir `{}`: {e}",
                    final_dir.display()
                )
            })?;
        }
        fs::rename(&tmp_dir, &final_dir).map_err(|e| {
            format!(
                "failed to move child artifact dir `{}` to `{}`: {e}",
                tmp_dir.display(),
                final_dir.display()
            )
        })?;
        fs::write(&stamp_path, format!("{content_hash}\n"))
            .map_err(|e| format!("failed to write `{}`: {e}", stamp_path.display()))?;
    }

    let dir = fs::canonicalize(&final_dir).unwrap_or(final_dir);
    let env = build_child_env(alias, env_component, built, &dir);
    Ok(StagedChild { dir, changed, env })
}

fn build_child_env(
    alias: &str,
    env_component: &str,
    built: &BuiltContract,
    dir: &Path,
) -> Vec<(String, String)> {
    let prefix = format!("PUYA_CHILD_{env_component}");
    let mut env = vec![
        (format!("{prefix}_DIR"), dir.display().to_string()),
        (format!("{prefix}_CRATE"), built.crate_name.clone()),
        (format!("{prefix}_ALIAS"), alias.to_string()),
        (
            format!("{prefix}_ARTIFACT_JSON"),
            dir.join("artifact.json").display().to_string(),
        ),
    ];
    let pairs = [
        ("APPROVAL_BIN", format!("{}.approval.bin", built.crate_name)),
        ("CLEAR_BIN", format!("{}.clear.bin", built.crate_name)),
        ("LOGICSIG_BIN", format!("{}.lsig.bin", built.crate_name)),
        ("ARC56", format!("{}.arc56.json", built.crate_name)),
    ];
    for (suffix, file) in pairs {
        if built.files.contains_key(&file) {
            env.push((format!("{prefix}_{suffix}"), dir.join(file).display().to_string()));
        }
    }
    env
}

fn render_artifact_json(
    alias: &str,
    env_component: &str,
    built: &BuiltContract,
    manifest_path: &Path,
    content_hash: &str,
) -> String {
    let file_name_opt = |name: String| -> Option<String> {
        built.files.contains_key(&name).then_some(name)
    };
    let crate_name = &built.crate_name;
    let approval_bin = file_name_opt(format!("{crate_name}.approval.bin"));
    let clear_bin = file_name_opt(format!("{crate_name}.clear.bin"));
    let lsig_bin = file_name_opt(format!("{crate_name}.lsig.bin"));
    let approval_teal = file_name_opt(format!("{crate_name}.approval.teal"));
    let clear_teal = file_name_opt(format!("{crate_name}.clear.teal"));
    let lsig_teal = file_name_opt(format!("{crate_name}.lsig.teal"));
    let arc56 = file_name_opt(format!("{crate_name}.arc56.json"));
    let size = |name: &Option<String>| -> Option<usize> {
        name.as_ref()
            .and_then(|n| built.files.get(n))
            .map(Vec::len)
    };

    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"schemaVersion\": 1,\n");
    out.push_str(&format!("  \"alias\": \"{}\",\n", json_escape(alias)));
    out.push_str(&format!(
        "  \"envPrefix\": \"PUYA_CHILD_{}\",\n",
        json_escape(env_component)
    ));
    out.push_str(&format!(
        "  \"packageName\": \"{}\",\n",
        json_escape(&built.package_name)
    ));
    out.push_str(&format!(
        "  \"crateName\": \"{}\",\n",
        json_escape(crate_name)
    ));
    out.push_str(&format!(
        "  \"manifest\": \"{}\",\n",
        json_escape(&manifest_path.display().to_string())
    ));
    write_json_opt_string(&mut out, "approvalProgram", &approval_bin, true);
    write_json_opt_string(&mut out, "clearStateProgram", &clear_bin, true);
    write_json_opt_string(&mut out, "logicsigProgram", &lsig_bin, true);
    write_json_opt_string(&mut out, "approvalTeal", &approval_teal, true);
    write_json_opt_string(&mut out, "clearStateTeal", &clear_teal, true);
    write_json_opt_string(&mut out, "logicsigTeal", &lsig_teal, true);
    write_json_opt_string(&mut out, "arc56", &arc56, true);
    write_json_opt_size(&mut out, "approvalProgramBytes", size(&approval_bin), true);
    write_json_opt_size(&mut out, "clearStateProgramBytes", size(&clear_bin), true);
    write_json_opt_size(&mut out, "logicsigProgramBytes", size(&lsig_bin), true);
    out.push_str("  \"files\": [\n");
    let names: Vec<&String> = built.files.keys().collect();
    for (i, name) in names.iter().enumerate() {
        let comma = if i + 1 < names.len() { "," } else { "" };
        out.push_str(&format!("    \"{}\"{comma}\n", json_escape(name)));
    }
    out.push_str("  ],\n");
    out.push_str(&format!(
        "  \"contentHash\": \"{}\"\n",
        json_escape(content_hash)
    ));
    out.push_str("}\n");
    out
}

fn write_json_opt_string(out: &mut String, key: &str, value: &Option<String>, comma: bool) {
    let tail = if comma { "," } else { "" };
    match value {
        Some(v) => out.push_str(&format!(
            "  \"{key}\": \"{}\"{tail}\n",
            json_escape(v)
        )),
        None => out.push_str(&format!("  \"{key}\": null{tail}\n")),
    }
}

fn write_json_opt_size(out: &mut String, key: &str, value: Option<usize>, comma: bool) {
    let tail = if comma { "," } else { "" };
    match value {
        Some(v) => out.push_str(&format!("  \"{key}\": {v}{tail}\n")),
        None => out.push_str(&format!("  \"{key}\": null{tail}\n")),
    }
}

/// Deterministic FNV-1a hash over sorted artifact names and contents.
pub fn content_hash(files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    let mut feed = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u128::from(byte);
            hash = hash.wrapping_mul(PRIME);
        }
    };
    for (name, bytes) in files {
        feed(name.as_bytes());
        feed(&[0]);
        feed(&bytes.len().to_le_bytes());
        feed(bytes);
    }
    format!("{hash:032x}")
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

/// Removes stale cached artifacts/fingerprints for a single crate so Cargo re-invokes
/// `rustc` (matching the test harness invalidation rule in AGENTS.md: leave `core` cached).
pub fn invalidate_crate_cache(profile_dir: &Path, crate_names: &[&str]) {
    let mut seen = HashSet::new();
    for crate_name in crate_names {
        if !seen.insert(*crate_name) {
            continue;
        }
        let _ = fs::remove_dir_all(profile_dir.join("build").join(crate_name));
        for suffix in ARTIFACT_SUFFIXES {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_artifact_suffixes() {
        assert_eq!(artifact_suffix("foo.approval.teal"), Some("approval.teal"));
        assert_eq!(artifact_suffix("foo.approval.bin"), Some("approval.bin"));
        assert_eq!(artifact_suffix("foo.arc56.json"), Some("arc56.json"));
        assert_eq!(artifact_suffix("foo.teal"), None);
    }

    #[test]
    fn content_hash_is_deterministic_and_order_independent() {
        let mut a = BTreeMap::new();
        a.insert("a.bin".to_string(), vec![1, 2, 3]);
        a.insert("b.bin".to_string(), vec![4]);
        let mut b = BTreeMap::new();
        b.insert("b.bin".to_string(), vec![4]);
        b.insert("a.bin".to_string(), vec![1, 2, 3]);
        assert_eq!(content_hash(&a), content_hash(&b));
        b.insert("a.bin".to_string(), vec![1, 2, 4]);
        assert_ne!(content_hash(&a), content_hash(&b));
    }
}
