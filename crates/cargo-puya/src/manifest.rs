//! Minimal Cargo.toml metadata reader for `cargo-puya` child-contract builds.
//!
//! We intentionally avoid external TOML dependencies so `cargo-puya` stays fully
//! offline-friendly. Only the handful of fields needed by the child-artifact pipeline
//! are extracted:
//! - `[package].name`
//! - `[lib].name` (optional crate-name override)
//! - `[package.metadata.puya.child_contracts]` table entries (`alias = "path"`)
//! - `[package.metadata.puya] child_contracts = { alias = "path", ... }` inline form

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct ChildSpec {
    pub alias: String,
    pub relative_path: String,
    pub manifest_path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct ContractManifest {
    pub package_name: String,
    pub crate_name: String,
    pub children: Vec<ChildSpec>,
}

impl ContractManifest {
    pub fn env_prefix(&self, alias: &str) -> Result<String, String> {
        let normalized = normalize_env_component(alias);
        if normalized.is_empty() {
            return Err(format!(
                "invalid child contract alias `{alias}` in `{}`: alias must contain ASCII letters or digits",
                self.package_name
            ));
        }
        Ok(normalized)
    }
}

/// Normalizes an alias into an uppercase env-var component (`[A-Z0-9_]`).
pub fn normalize_env_component(alias: &str) -> String {
    let mut out = String::new();
    for ch in alias.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        } else {
            out.push('_');
        }
    }
    out
}

/// Returns true when `alias` is a valid bare TOML key / usable env-var alias.
fn validate_alias(alias: &str) -> Result<(), String> {
    if alias.is_empty() {
        return Err("child contract alias must not be empty".to_string());
    }
    if !alias
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(format!(
            "invalid child contract alias `{alias}`: only ASCII letters, digits, `_`, and `-` are allowed"
        ));
    }
    if alias.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        return Err(format!(
            "invalid child contract alias `{alias}`: alias must not start with a digit"
        ));
    }
    Ok(())
}

/// Parses a package manifest, or returns `Ok(None)` for a workspace-only manifest
/// (one with `[workspace]` and no `[package]` table).
pub fn parse_manifest_optional(
    manifest_path: &Path,
) -> Result<Option<ContractManifest>, String> {
    let text = fs::read_to_string(manifest_path)
        .map_err(|e| format!("failed to read manifest `{}`: {e}", manifest_path.display()))?;
    let manifest_dir = manifest_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    let mut section = String::new();
    let mut has_package_section = false;
    let mut has_workspace_section = false;
    let mut package_name: Option<String> = None;
    let mut lib_name: Option<String> = None;
    let mut raw_children: Vec<(String, String)> = Vec::new();

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let inner = line[1..line.len() - 1].trim();
            section = inner.to_string();
            if section == "package" {
                has_package_section = true;
            } else if section == "workspace" {
                has_workspace_section = true;
            }
            continue;
        }

        let Some((key_raw, value_raw)) = split_key_value(line) else {
            continue;
        };
        let key = unquote_key(key_raw.trim());
        let value = value_raw.trim();

        match section.as_str() {
            "package" if key == "name" => {
                package_name = Some(parse_string_value(value, manifest_path, line_no)?);
            }
            "lib" if key == "name" => {
                lib_name = Some(parse_string_value(value, manifest_path, line_no)?);
            }
            "package.metadata.puya.child_contracts" => {
                let path = parse_string_value(value, manifest_path, line_no)?;
                raw_children.push((key, path));
            }
            "package.metadata.puya" if key == "child_contracts" => {
                let entries = parse_inline_table(value, manifest_path, line_no)?;
                raw_children.extend(entries);
            }
            _ => {}
        }
    }

    let package_name = match package_name {
        Some(name) => name,
        None if has_workspace_section && !has_package_section => return Ok(None),
        None => {
            return Err(format!(
                "manifest `{}` is missing `[package].name`",
                manifest_path.display()
            ));
        }
    };
    let crate_name = lib_name.unwrap_or_else(|| package_name.replace('-', "_"));

    let mut children = Vec::new();
    let mut seen_aliases = std::collections::HashSet::new();
    let mut seen_env_names = std::collections::HashSet::new();
    for (alias, relative_path) in raw_children {
        validate_alias(&alias).map_err(|e| format!("{} in `{}`", e, manifest_path.display()))?;
        if !seen_aliases.insert(alias.clone()) {
            return Err(format!(
                "duplicate child contract alias `{alias}` in `{}`",
                manifest_path.display()
            ));
        }
        let env_component = normalize_env_component(&alias);
        if !seen_env_names.insert(env_component.clone()) {
            return Err(format!(
                "child contract alias `{alias}` in `{}` collides with another alias after env-var normalization (`{env_component}`)",
                manifest_path.display()
            ));
        }
        let resolved = if Path::new(&relative_path).is_absolute() {
            PathBuf::from(&relative_path)
        } else {
            manifest_dir.join(&relative_path)
        };
        let child_manifest = if resolved.is_dir() || relative_path.ends_with('/') {
            resolved.join("Cargo.toml")
        } else if resolved.file_name().and_then(|n| n.to_str()) == Some("Cargo.toml") {
            resolved
        } else {
            // Treat an existing/declared non-Cargo path as a directory; error messages
            // will point at the expected `Cargo.toml` path.
            resolved.join("Cargo.toml")
        };
        children.push(ChildSpec {
            alias,
            relative_path,
            manifest_path: child_manifest,
        });
    }

    Ok(Some(ContractManifest {
        package_name,
        crate_name,
        children,
    }))
}

pub fn parse_manifest(manifest_path: &Path) -> Result<ContractManifest, String> {
    parse_manifest_optional(manifest_path)?.ok_or_else(|| {
        format!(
            "manifest `{}` is a workspace-only manifest with no `[package]` table",
            manifest_path.display()
        )
    })
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_basic = false;
    let mut in_literal = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_basic {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_basic = false;
            }
        } else if in_literal {
            if ch == '\'' {
                in_literal = false;
            }
        } else {
            match ch {
                '"' => in_basic = true,
                '\'' => in_literal = true,
                '#' => return &line[..idx],
                _ => {}
            }
        }
    }
    line
}

fn split_key_value(line: &str) -> Option<(&str, &str)> {
    let mut in_basic = false;
    let mut in_literal = false;
    let mut escaped = false;
    let mut brace_depth = 0usize;
    for (idx, ch) in line.char_indices() {
        if in_basic {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_basic = false;
            }
        } else if in_literal {
            if ch == '\'' {
                in_literal = false;
            }
        } else {
            match ch {
                '"' => in_basic = true,
                '\'' => in_literal = true,
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                '=' if brace_depth == 0 => return Some((&line[..idx], &line[idx + 1..])),
                _ => {}
            }
        }
    }
    None
}

fn unquote_key(key: &str) -> String {
    let trimmed = key.trim();
    if (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
        || (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
    {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_string_value(value: &str, manifest_path: &Path, line_no: usize) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(ch);
            }
        }
        return Ok(out);
    }
    if trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2 {
        return Ok(trimmed[1..trimmed.len() - 1].to_string());
    }
    Err(format!(
        "expected a quoted string at `{}` line {line_no}, found `{trimmed}`",
        manifest_path.display()
    ))
}

fn parse_inline_table(
    value: &str,
    manifest_path: &Path,
    line_no: usize,
) -> Result<Vec<(String, String)>, String> {
    let trimmed = value.trim();
    if !(trimmed.starts_with('{') && trimmed.ends_with('}')) {
        return Err(format!(
            "expected an inline table for `child_contracts` at `{}` line {line_no}, found `{trimmed}`",
            manifest_path.display()
        ));
    }
    let inner = trimmed[1..trimmed.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    let mut start = 0usize;
    let mut in_basic = false;
    let mut in_literal = false;
    let mut escaped = false;
    let bytes = inner.as_bytes();
    for idx in 0..=bytes.len() {
        let ch = if idx < bytes.len() { Some(bytes[idx] as char) } else { None };
        if let Some(ch) = ch {
            if in_basic {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_basic = false;
                }
                continue;
            }
            if in_literal {
                if ch == '\'' {
                    in_literal = false;
                }
                continue;
            }
            match ch {
                '"' => in_basic = true,
                '\'' => in_literal = true,
                ',' => {
                    let part = inner[start..idx].trim();
                    if !part.is_empty() {
                        entries.push(parse_inline_entry(part, manifest_path, line_no)?);
                    }
                    start = idx + 1;
                }
                _ => {}
            }
        } else {
            let part = inner[start..idx].trim();
            if !part.is_empty() {
                entries.push(parse_inline_entry(part, manifest_path, line_no)?);
            }
        }
    }
    Ok(entries)
}

fn parse_inline_entry(
    part: &str,
    manifest_path: &Path,
    line_no: usize,
) -> Result<(String, String), String> {
    let (key, val) = split_key_value(part).ok_or_else(|| {
        format!(
            "malformed entry `{part}` in `child_contracts` at `{}` line {line_no}",
            manifest_path.display()
        )
    })?;
    Ok((
        unquote_key(key.trim()),
        parse_string_value(val, manifest_path, line_no)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_aliases() {
        assert_eq!(normalize_env_component("child"), "CHILD");
        assert_eq!(normalize_env_component("child-a"), "CHILD_A");
        assert_eq!(normalize_env_component("a_b"), "A_B");
    }
}
