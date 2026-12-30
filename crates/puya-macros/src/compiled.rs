//! Expansion for `compile_contract!`: reads Phase 5A child artifacts exposed via
//! `PUYA_CHILD_<ALIAS>_*` environment variables, parses `<crate>.arc56.json` metadata, and
//! emits a zero-sized contract descriptor implementing `puya_sdk::compiled::CompiledContract`
//! with `include_bytes!`-backed program pages and associated constants for schema totals,
//! method selectors and template-variable metadata.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use proc_macro::{Literal, TokenStream, TokenTree};

use crate::sha512_256::arc4_selector;

fn compile_err(msg: &str) -> TokenStream {
    let escaped = msg.replace('\\', "\\\\").replace('"', "\\\"");
    format!("compile_error!(\"{escaped}\");")
        .parse()
        .expect("valid compile_error")
}

fn rust_string_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{{{:x}}}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

// ---------------------------------------------------------------------------
// Minimal zero-dependency JSON parser (enough for ARC-56 metadata)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Json {
    Null,
    Bool(bool),
    Number(u64),
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries
                .iter()
                .find_map(|(k, v)| (k == key).then_some(v)),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Number(n) => Some(*n),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(a) => Some(a),
            _ => None,
        }
    }

    fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(o) => Some(o),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Json::Str(self.parse_string()?)),
            Some(b't') => {
                self.expect_literal("true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.expect_literal("false")?;
                Ok(Json::Bool(false))
            }
            Some(b'n') => {
                self.expect_literal("null")?;
                Ok(Json::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(other) => Err(format!(
                "unexpected byte `{}` at offset {}",
                other as char, self.pos
            )),
            None => Err("unexpected end of JSON".to_string()),
        }
    }

    fn expect_literal(&mut self, lit: &str) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("expected `{lit}` at offset {}", self.pos))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected string at offset {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self
                        .peek()
                        .ok_or_else(|| "unterminated JSON escape".to_string())?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let ch = self
                                    .peek()
                                    .ok_or_else(|| "unterminated unicode escape".to_string())?;
                                self.pos += 1;
                                code = code * 16
                                    + match ch {
                                        b'0'..=b'9' => u32::from(ch - b'0'),
                                        b'a'..=b'f' => u32::from(ch - b'a' + 10),
                                        b'A'..=b'F' => u32::from(ch - b'A' + 10),
                                        _ => return Err("invalid unicode escape".to_string()),
                                    };
                            }
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        other => out.push(other as char),
                    }
                }
                b if b < 0x80 => out.push(b as char),
                first => {
                    // Decode a UTF-8 sequence starting with `first`.
                    let start = self.pos - 1;
                    let len = if first & 0xe0 == 0xc0 {
                        2
                    } else if first & 0xf0 == 0xe0 {
                        3
                    } else {
                        4
                    };
                    let end = (start + len).min(self.bytes.len());
                    let slice = &self.bytes[start..end];
                    let s = std::str::from_utf8(slice)
                        .map_err(|_| "invalid UTF-8 in JSON string".to_string())?;
                    out.push_str(s);
                    self.pos = end;
                }
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        // Ignore fractional/exponent parts (not used by ARC-56 metadata we read).
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            while matches!(
                self.peek(),
                Some(b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
            ) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid number in JSON".to_string())?;
        let value = text
            .parse::<i128>()
            .map_err(|_| format!("invalid JSON number `{text}`"))?;
        Ok(Json::Number(value.max(0) as u64))
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.pos += 1;
                return Ok(Json::Array(items));
            }
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(format!("expected `,` or `]` at offset {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                return Ok(Json::Object(entries));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected `:` at offset {}", self.pos));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(entries));
                }
                _ => return Err(format!("expected `,` or `}}` at offset {}", self.pos)),
            }
        }
    }
}

fn parse_json(input: &str) -> Result<Json, String> {
    let mut parser = JsonParser::new(input);
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!("trailing data in JSON at offset {}", parser.pos));
    }
    Ok(value)
}

// ---------------------------------------------------------------------------
// ARC-56 metadata extraction
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct MethodInfo {
    name: String,
    signature: String,
    selector: [u8; 4],
    create_actions: Vec<String>,
    call_actions: Vec<String>,
    readonly: bool,
}

#[derive(Clone, Debug)]
struct TemplateVarInfo {
    name: String,
    /// Actual ARC-56 `templateVariables.*.type` string (e.g. `AVMUint64`, `address`,
    /// `string`, `byte[32]`, `AVMBytes`). Substitution classifies only `AVMUint64` as integer
    /// and treats every other type string as bytes, while diagnostics report this exact value.
    ty: String,
}

/// Returns whether a child ARC-56 template-variable type is substituted as an integer.
///
/// Only the native AVM execution label `AVMUint64` is treated as `int`; all other type
/// strings (including typed ABI labels such as `uint64` or `bool`) stay on the legacy bytes
/// substitution path until the template-variant builder gains ABI-aware encoding.
fn is_avm_uint64_template_type(ty: &str) -> bool {
    ty == "AVMUint64"
}

#[derive(Clone, Debug, Default)]
struct SchemaTotals {
    global_uints: u64,
    global_bytes: u64,
    local_uints: u64,
    local_bytes: u64,
}

fn expand_abi_type(
    ty: &str,
    structs: &HashMap<String, Vec<(String, String)>>,
    visiting: &mut HashSet<String>,
) -> String {
    let ty = ty.trim();
    if let Some(base) = ty.strip_suffix("[]") {
        return format!("{}[]", expand_abi_type(base, structs, visiting));
    }
    if ty.ends_with(']')
        && let Some(open) = ty.rfind('[')
    {
        let base = ty[..open].trim();
        let len_part = &ty[open..];
        return format!("{}{}", expand_abi_type(base, structs, visiting), len_part);
    }
    if ty.starts_with('(') && ty.ends_with(')') {
        let inner = &ty[1..ty.len() - 1];
        let parts = split_top_level_csv(inner);
        let expanded: Vec<String> = parts
            .iter()
            .map(|p| expand_abi_type(p, structs, visiting))
            .collect();
        return format!("({})", expanded.join(","));
    }
    if let Some(fields) = structs.get(ty) {
        if !visiting.insert(ty.to_string()) {
            return ty.to_string();
        }
        let expanded: Vec<String> = fields
            .iter()
            .map(|(_, fty)| expand_abi_type(fty, structs, visiting))
            .collect();
        visiting.remove(ty);
        return format!("({})", expanded.join(","));
    }
    ty.to_string()
}

fn split_top_level_csv(input: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '(' | '[' | '<' => depth += 1,
            ')' | ']' | '>' => depth -= 1,
            ',' if depth == 0 => {
                let part = input[start..idx].trim();
                if !part.is_empty() {
                    parts.push(part.to_string());
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        parts.push(tail.to_string());
    }
    parts
}

fn extract_arc56_metadata(
    arc56_text: &str,
) -> Result<(SchemaTotals, Vec<MethodInfo>, Vec<TemplateVarInfo>), String> {
    let root = parse_json(arc56_text).map_err(|e| format!("invalid ARC-56 JSON: {e}"))?;

    let mut totals = SchemaTotals::default();
    if let Some(schema) = root.get("state").and_then(|s| s.get("schema")) {
        if let Some(global) = schema.get("global") {
            totals.global_uints = global.get("ints").and_then(Json::as_u64).unwrap_or(0);
            totals.global_bytes = global.get("bytes").and_then(Json::as_u64).unwrap_or(0);
        }
        if let Some(local) = schema.get("local") {
            totals.local_uints = local.get("ints").and_then(Json::as_u64).unwrap_or(0);
            totals.local_bytes = local.get("bytes").and_then(Json::as_u64).unwrap_or(0);
        }
    }

    let mut structs: HashMap<String, Vec<(String, String)>> = HashMap::new();
    if let Some(structs_obj) = root.get("structs").and_then(Json::as_object) {
        for (name, fields_json) in structs_obj {
            let mut fields = Vec::new();
            if let Some(arr) = fields_json.as_array() {
                for field in arr {
                    let fname = field
                        .get("name")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    let fty = field
                        .get("type")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    fields.push((fname, fty));
                }
            }
            structs.insert(name.clone(), fields);
        }
    }

    let mut methods = Vec::new();
    if let Some(methods_json) = root.get("methods").and_then(Json::as_array) {
        for method in methods_json {
            let name = method
                .get("name")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }
            let mut arg_types = Vec::new();
            if let Some(args) = method.get("args").and_then(Json::as_array) {
                for arg in args {
                    let ty = arg
                        .get("type")
                        .and_then(Json::as_str)
                        .unwrap_or("void");
                    let mut visiting = HashSet::new();
                    arg_types.push(expand_abi_type(ty, &structs, &mut visiting));
                }
            }
            let return_ty = method
                .get("returns")
                .and_then(|r| r.get("type"))
                .and_then(Json::as_str)
                .unwrap_or("void");
            let mut visiting = HashSet::new();
            let return_sig = expand_abi_type(return_ty, &structs, &mut visiting);
            let signature = format!("{name}({}){return_sig}", arg_types.join(","));
            let selector = arc4_selector(&signature);

            let mut create_actions = Vec::new();
            let mut call_actions = Vec::new();
            if let Some(actions) = method.get("actions") {
                if let Some(arr) = actions.get("create").and_then(Json::as_array) {
                    create_actions = arr
                        .iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect();
                }
                if let Some(arr) = actions.get("call").and_then(Json::as_array) {
                    call_actions = arr
                        .iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect();
                }
            }
            let readonly = method
                .get("readonly")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            methods.push(MethodInfo {
                name,
                signature,
                selector,
                create_actions,
                call_actions,
                readonly,
            });
        }
    }

    let mut template_vars = Vec::new();
    if let Some(tv_obj) = root.get("templateVariables").and_then(Json::as_object) {
        for (name, info) in tv_obj {
            let ty = info
                .get("type")
                .and_then(Json::as_str)
                .unwrap_or("AVMBytes")
                .to_string();
            template_vars.push(TemplateVarInfo {
                name: name.clone(),
                ty,
            });
        }
    }

    Ok((totals, methods, template_vars))
}

// ---------------------------------------------------------------------------
// Token parsing / code generation
// ---------------------------------------------------------------------------

fn normalize_env_component(alias: &str) -> String {
    let mut out = String::with_capacity(alias.len());
    for ch in alias.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        } else {
            out.push('_');
        }
    }
    out
}

fn unquote_string_literal(lit: &Literal) -> Result<String, String> {
    let text = lit.to_string();
    if !(text.starts_with('"') && text.ends_with('"') && text.len() >= 2) {
        return Err(format!("expected a double-quoted string literal, found `{text}`"));
    }
    // Rust string literal decoding for common escapes; proc-macro receives raw literal spelling.
    let inner = &text[1..text.len() - 1];
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('0') => out.push('\0'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => return Err("unterminated string escape".to_string()),
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_alias_token(tokens: &[TokenTree]) -> Result<String, String> {
    if tokens.len() != 1 {
        return Err(
            "compile_contract! expects a single alias argument like `compile_contract!(\"child\")` or `compile_contract!(Child = \"child\")`"
                .to_string(),
        );
    }
    match &tokens[0] {
        TokenTree::Literal(lit) => unquote_string_literal(lit),
        TokenTree::Ident(ident) => Ok(ident.to_string()),
        _ => Err("compile_contract! alias must be a string literal or identifier".to_string()),
    }
}

fn sanitize_const_ident(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        out.insert(0, '_');
    }
    out
}

fn token_stream_to_attr_string(tokens: &[TokenTree]) -> String {
    tokens
        .iter()
        .map(TokenTree::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Debug)]
enum TemplateValueLit {
    Int(u64),
    Bytes(Vec<u8>),
}

#[derive(Clone, Debug, Default)]
struct CompileOptions {
    template_vars: BTreeMap<String, TemplateValueLit>,
    template_vars_prefix: Option<String>,
}

struct ContractInput {
    vis: String,
    marker_name: String,
    alias: String,
    expression_form: bool,
    options: CompileOptions,
}

fn split_top_level_commas_tokens(tokens: &[TokenTree]) -> Vec<Vec<TokenTree>> {
    let mut out = Vec::new();
    let mut current = Vec::new();
    for tt in tokens {
        if matches!(tt, TokenTree::Punct(p) if p.as_char() == ',') {
            out.push(std::mem::take(&mut current));
        } else {
            current.push(tt.clone());
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn parse_int_literal(lit: &Literal) -> Result<u64, String> {
    let text = lit.to_string();
    let trimmed = text.trim();
    let digits = trimmed.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16)
            .map_err(|_| format!("invalid integer literal `{text}`"))
    } else if let Some(bin) = digits.strip_prefix("0b").or_else(|| digits.strip_prefix("0B")) {
        u64::from_str_radix(bin, 2).map_err(|_| format!("invalid integer literal `{text}`"))
    } else if let Some(oct) = digits.strip_prefix("0o").or_else(|| digits.strip_prefix("0O")) {
        u64::from_str_radix(oct, 8).map_err(|_| format!("invalid integer literal `{text}`"))
    } else {
        digits
            .parse::<u64>()
            .map_err(|_| format!("invalid integer literal `{text}`"))
    }
}

fn decode_string_escapes(inner: &str) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push(b'\n'),
                Some('r') => out.push(b'\r'),
                Some('t') => out.push(b'\t'),
                Some('0') => out.push(0),
                Some('\\') => out.push(b'\\'),
                Some('"') => out.push(b'"'),
                Some('\'') => out.push(b'\''),
                Some('x') => {
                    let hi = chars.next().ok_or_else(|| "truncated \\x escape".to_string())?;
                    let lo = chars.next().ok_or_else(|| "truncated \\x escape".to_string())?;
                    let hex = format!("{hi}{lo}");
                    let b = u8::from_str_radix(&hex, 16)
                        .map_err(|_| format!("invalid hex escape \\x{hex}"))?;
                    out.push(b);
                }
                Some('u') => {
                    if chars.peek() == Some(&'{') {
                        chars.next();
                        let mut hex = String::new();
                        for c in chars.by_ref() {
                            if c == '}' {
                                break;
                            }
                            hex.push(c);
                        }
                        let code = u32::from_str_radix(&hex, 16)
                            .map_err(|_| format!("invalid unicode escape \\u{{{hex}}}"))?;
                        let c = char::from_u32(code)
                            .ok_or_else(|| format!("invalid unicode scalar \\u{{{hex}}}"))?;
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                    } else {
                        return Err("expected `{` after \\u".to_string());
                    }
                }
                Some(other) => {
                    out.push(b'\\');
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(other.encode_utf8(&mut buf).as_bytes());
                }
                None => return Err("unterminated string escape".to_string()),
            }
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        }
    }
    Ok(out)
}

fn parse_template_value_literal(lit: &Literal) -> Result<TemplateValueLit, String> {
    let text = lit.to_string();
    if text.starts_with('"') && text.ends_with('"') && text.len() >= 2 {
        let bytes = decode_string_escapes(&text[1..text.len() - 1])?;
        return Ok(TemplateValueLit::Bytes(bytes));
    }
    if let Some(rest) = text.strip_prefix("b\"")
        && let Some(inner) = rest.strip_suffix('"')
    {
        return Ok(TemplateValueLit::Bytes(decode_string_escapes(inner)?));
    }
    if text.starts_with("br")
        && let Some(start) = text.find('"')
        && text.ends_with('"')
        && text.len() > start + 1
    {
        return Ok(TemplateValueLit::Bytes(
            text.as_bytes()[start + 1..text.len() - 1].to_vec(),
        ));
    }
    if text.starts_with(|c: char| c.is_ascii_digit()) {
        return Ok(TemplateValueLit::Int(parse_int_literal(lit)?));
    }
    Err(format!(
        "template variable value must be an integer, string, or byte-string literal, found `{text}`"
    ))
}

fn parse_compile_options(tokens: &[TokenTree]) -> Result<CompileOptions, String> {
    let mut options = CompileOptions::default();
    let mut i = 0usize;
    let mut expect_option = true;
    while i < tokens.len() {
        if matches!(&tokens[i], TokenTree::Punct(p) if p.as_char() == ',') {
            i += 1;
            expect_option = true;
            continue;
        }
        if !expect_option {
            return Err("expected `,` between `compile_contract!` options".to_string());
        }
        let Some(TokenTree::Ident(name)) = tokens.get(i) else {
            return Err("compile_contract! option must be an identifier".to_string());
        };
        let name = name.to_string();
        i += 1;
        if !matches!(tokens.get(i), Some(TokenTree::Punct(p)) if p.as_char() == '=') {
            return Err(format!("compile_contract! option `{name}` expects `=`"));
        }
        i += 1;
        match name.as_str() {
            "template_vars_prefix" => {
                let Some(TokenTree::Literal(lit)) = tokens.get(i) else {
                    return Err("`template_vars_prefix` expects a string literal".to_string());
                };
                let prefix = unquote_string_literal(lit)?;
                options.template_vars_prefix = Some(prefix);
                i += 1;
            }
            "template_vars" => {
                let Some(TokenTree::Group(group)) = tokens.get(i) else {
                    return Err(
                        "`template_vars` expects a braced map `{ \"NAME\": value, ... }`"
                            .to_string(),
                    );
                };
                if group.delimiter() != proc_macro::Delimiter::Brace {
                    return Err(
                        "`template_vars` expects a braced map `{ \"NAME\": value, ... }`"
                            .to_string(),
                    );
                }
                let inner: Vec<TokenTree> = group.stream().into_iter().collect();
                for entry in split_top_level_commas_tokens(&inner) {
                    if entry.is_empty() {
                        continue;
                    }
                    let key = match entry.first() {
                        Some(TokenTree::Literal(lit)) => unquote_string_literal(lit)?,
                        Some(TokenTree::Ident(id)) => id.to_string(),
                        _ => {
                            return Err(
                                "`template_vars` entry key must be a string literal or identifier"
                                    .to_string(),
                            );
                        }
                    };
                    let sep_idx = entry
                        .iter()
                        .position(|tt| {
                            matches!(tt, TokenTree::Punct(p) if p.as_char() == ':' || p.as_char() == '=')
                        })
                        .ok_or_else(|| {
                            format!("`template_vars` entry `{key}` expects `:` before its value")
                        })?;
                    if entry.len() != sep_idx + 2 {
                        return Err(format!(
                            "`template_vars` entry `{key}` expects a single literal value"
                        ));
                    }
                    let Some(TokenTree::Literal(lit)) = entry.get(sep_idx + 1) else {
                        return Err(format!(
                            "`template_vars` entry `{key}` expects a literal value"
                        ));
                    };
                    let value = parse_template_value_literal(lit)?;
                    options.template_vars.insert(key, value);
                }
                i += 1;
            }
            other => {
                return Err(format!(
                    "unknown compile_contract! option `{other}` (expected `template_vars` or `template_vars_prefix`)"
                ));
            }
        }
        expect_option = false;
    }
    Ok(options)
}

fn parse_input(input: TokenStream) -> Result<ContractInput, String> {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    if tokens.is_empty() {
        return Err("compile_contract! requires a child alias".to_string());
    }
    let first_comma_idx = tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Punct(p) if p.as_char() == ','));
    let eq_idx = tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Punct(p) if p.as_char() == '='));
    if let Some(eq_idx) = eq_idx
        && first_comma_idx.is_none_or(|comma_idx| eq_idx < comma_idx)
    {
        let left = &tokens[..eq_idx];
        let right = &tokens[eq_idx + 1..];
        if left.is_empty() {
            return Err("compile_contract! item form requires a type name before `=`".to_string());
        }
        if right.is_empty() {
            return Err("compile_contract! item form requires an alias after `=`".to_string());
        }
        let alias = parse_alias_token(&right[..1])?;
        let options = if right.len() > 1 {
            parse_compile_options(&right[1..])?
        } else {
            CompileOptions::default()
        };
        let name_idx = left
            .iter()
            .rposition(|tt| matches!(tt, TokenTree::Ident(_)))
            .ok_or_else(|| "compile_contract! item form requires a type name before `=`".to_string())?;
        let marker_name = left[name_idx].to_string();
        let struct_kw_idx = left
            .iter()
            .position(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "struct"));
        let vis_end = struct_kw_idx.unwrap_or(name_idx);
        let vis = if vis_end == 0 {
            String::new()
        } else {
            format!("{} ", token_stream_to_attr_string(&left[..vis_end]))
        };
        Ok(ContractInput {
            vis,
            marker_name,
            alias,
            expression_form: false,
            options,
        })
    } else {
        let alias = parse_alias_token(&tokens[..1])?;
        let options = if tokens.len() > 1 {
            parse_compile_options(&tokens[1..])?
        } else {
            CompileOptions::default()
        };
        Ok(ContractInput {
            vis: String::new(),
            marker_name: "__PuyaCompiledContract".to_string(),
            alias,
            expression_form: true,
            options,
        })
    }
}

fn list_available_children() -> String {
    if let Ok(aliases) = std::env::var("PUYA_CHILD_ALIASES")
        && !aliases.trim().is_empty()
    {
        return format!("declared child aliases: {aliases}");
    }
    let mut found: Vec<String> = std::env::vars()
        .filter_map(|(k, _)| {
            k.strip_prefix("PUYA_CHILD_")
                .and_then(|rest| rest.strip_suffix("_DIR"))
                .map(str::to_string)
        })
        .collect();
    found.sort();
    if found.is_empty() {
        "no PUYA_CHILD_*_DIR environment variables are set; build the parent with `cargo-puya build --offline` and declare the child under `[package.metadata.puya.child_contracts]`"
            .to_string()
    } else {
        format!("available child env prefixes: {}", found.join(", "))
    }
}

fn resolve_artifact_paths(
    alias: &str,
) -> Result<(PathBuf, PathBuf, PathBuf, String, PathBuf), String> {
    let env_component = normalize_env_component(alias);
    if env_component.is_empty() {
        return Err(format!("invalid child contract alias `{alias}`"));
    }
    let prefix = format!("PUYA_CHILD_{env_component}");
    let dir = std::env::var(format!("{prefix}_DIR")).map_err(|_| {
        format!(
            "compile_contract! could not find child contract `{alias}`: `{prefix}_DIR` is not set ({})",
            list_available_children()
        )
    })?;
    let dir = PathBuf::from(dir);
    let crate_name = std::env::var(format!("{prefix}_CRATE")).unwrap_or_else(|_| {
        let artifact_json = dir.join("artifact.json");
        if let Ok(text) = fs::read_to_string(&artifact_json)
            && let Ok(json) = parse_json(&text)
            && let Some(name) = json.get("crateName").and_then(Json::as_str)
        {
            return name.to_string();
        }
        alias.replace('-', "_")
    });
    let approval_bin = std::env::var(format!("{prefix}_APPROVAL_BIN"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| dir.join(format!("{crate_name}.approval.bin")));
    let clear_bin = std::env::var(format!("{prefix}_CLEAR_BIN"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| dir.join(format!("{crate_name}.clear.bin")));
    let arc56 = std::env::var(format!("{prefix}_ARC56"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| dir.join(format!("{crate_name}.arc56.json")));
    let artifact_json = std::env::var(format!("{prefix}_ARTIFACT_JSON"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| dir.join("artifact.json"));

    if !approval_bin.is_file() {
        return Err(format!(
            "compile_contract! child `{alias}` has no approval program bytecode at `{}`. \
             Ensure the child is a `#[contract]` built by `cargo-puya` (LogicSig children cannot be created with `compile_contract!`/`Arc4Create`).",
            approval_bin.display()
        ));
    }
    if !clear_bin.is_file() {
        return Err(format!(
            "compile_contract! child `{alias}` has no clear-state program bytecode at `{}`. \
             Ensure the child crate is built by `cargo-puya` and emits a clear program (generated automatically by `#[contract]`).",
            clear_bin.display()
        ));
    }
    if !arc56.is_file() {
        return Err(format!(
            "compile_contract! child `{alias}` has no ARC-56 metadata at `{}`. \
             Ensure the child crate is built by `cargo-puya` with ARC-56 emission enabled.",
            arc56.display()
        ));
    }
    Ok((approval_bin, clear_bin, arc56, crate_name, artifact_json))
}

fn page_ranges(len: usize) -> Vec<(usize, usize)> {
    let mut pages = Vec::new();
    let mut start = 0usize;
    while start < len {
        let end = (start + 4096).min(len);
        pages.push((start, end));
        start = end;
    }
    pages
}

fn render_method_selector_fn(methods: &[MethodInfo]) -> String {
    let mut out = String::new();
    out.push_str("    fn method_selector(name: &str) -> ::core::option::Option<puya_sdk::Bytes> {\n");
    out.push_str("        let __name = puya_sdk::Bytes::from_str(name);\n");
    for m in methods {
        out.push_str(&format!(
            "        if __name == puya_sdk::Bytes::from_str({}) {{\n            return ::core::option::Option::Some(puya_sdk::Bytes::from_slice(&[0x{:02x}u8, 0x{:02x}u8, 0x{:02x}u8, 0x{:02x}u8]));\n        }}\n",
            rust_string_lit(&m.name),
            m.selector[0],
            m.selector[1],
            m.selector[2],
            m.selector[3],
        ));
    }
    out.push_str("        ::core::option::Option::None\n    }\n");
    out
}

fn render_template_kind_fn(template_vars: &[TemplateVarInfo]) -> String {
    let mut out = String::new();
    out.push_str("    fn template_variable_kind(name: &str) -> ::core::option::Option<puya_sdk::compiled::TemplateVarKind> {\n");
    out.push_str("        let __name = puya_sdk::Bytes::from_str(name);\n");
    for tv in template_vars {
        let variant = if is_avm_uint64_template_type(&tv.ty) {
            "Uint64"
        } else {
            "Bytes"
        };
        out.push_str(&format!(
            "        if __name == puya_sdk::Bytes::from_str({}) {{\n            return ::core::option::Option::Some(puya_sdk::compiled::TemplateVarKind::{variant});\n        }}\n",
            rust_string_lit(&tv.name),
        ));
    }
    out.push_str("        ::core::option::Option::None\n    }\n");
    out
}

fn fnv64_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn resolve_template_variable(
    key: &str,
    value: &TemplateValueLit,
    prefix: &str,
    metadata: &[TemplateVarInfo],
) -> Result<(String, String), String> {
    let candidate_prefixed = format!("{prefix}{key}");
    let meta = metadata
        .iter()
        .find(|tv| tv.name == candidate_prefixed)
        .or_else(|| {
            if prefix == "TMPL_" {
                metadata.iter().find(|tv| tv.name == key)
            } else {
                None
            }
        })
        .or_else(|| metadata.iter().find(|tv| tv.name == key))
        .ok_or_else(|| {
            let available = metadata
                .iter()
                .map(|tv| format!("{} ({})", tv.name, tv.ty))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "child template variable `{key}` (prefix `{prefix}`) was not found in child ARC-56 templateVariables [{available}]"
            )
        })?;
    let raw_name = if meta.name == candidate_prefixed {
        candidate_prefixed
    } else if meta.name == key {
        if prefix == "TMPL_" && key != "TMPL_" {
            // ARC-56 strips the default `TMPL_` prefix; the TEAL template name restores it.
            format!("TMPL_{key}")
        } else {
            key.to_string()
        }
    } else {
        candidate_prefixed
    };
    let line_kind = if is_avm_uint64_template_type(&meta.ty) {
        match value {
            TemplateValueLit::Int(v) => format!("int\t{v}"),
            TemplateValueLit::Bytes(_) => {
                return Err(format!(
                    "template variable `{}` has type {}; pass an integer literal for `{key}`",
                    meta.name, meta.ty
                ));
            }
        }
    } else {
        match value {
            TemplateValueLit::Bytes(bytes) => format!("bytes\t{}", encode_hex(bytes)),
            TemplateValueLit::Int(_) => {
                return Err(format!(
                    "template variable `{}` has type {}; pass a string or byte-string literal for `{key}`",
                    meta.name, meta.ty
                ));
            }
        }
    };
    Ok((raw_name, line_kind))
}

fn build_template_variant(
    input: &ContractInput,
    crate_name: &str,
    artifact_json_path: &Path,
    metadata: &[TemplateVarInfo],
) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let prefix = input.options.template_vars_prefix.as_deref().unwrap_or("TMPL_");
    let mut assignments: Vec<(String, String)> = Vec::new();
    for (key, value) in &input.options.template_vars {
        assignments.push(resolve_template_variable(key, value, prefix, metadata)?);
    }
    assignments.sort_by(|a, b| a.0.cmp(&b.0));

    let artifact_json = fs::read_to_string(artifact_json_path).map_err(|e| {
        format!(
            "compile_contract! template variables require child artifact metadata `{}`: {e}",
            artifact_json_path.display()
        )
    })?;
    let artifact_root_json = parse_json(&artifact_json)
        .map_err(|e| format!("invalid child artifact.json: {e}"))?;
    let manifest = artifact_root_json
        .get("manifest")
        .and_then(Json::as_str)
        .ok_or_else(|| "child artifact.json is missing `manifest`".to_string())?;
    let base_content_hash = artifact_root_json
        .get("contentHash")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();

    let mut hash = 0xcbf29ce484222325u64;
    fnv64_update(&mut hash, input.alias.as_bytes());
    fnv64_update(&mut hash, &[0]);
    if let Ok(backend_path) = std::env::var("PUYA_BUILD_BACKEND") {
        fnv64_update(&mut hash, backend_path.as_bytes());
        fnv64_update(&mut hash, &[0]);
        if let Ok(meta) = fs::metadata(&backend_path) {
            fnv64_update(&mut hash, &meta.len().to_le_bytes());
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| (d.as_secs(), d.subsec_nanos()))
                .unwrap_or((0, 0));
            fnv64_update(&mut hash, &mtime.0.to_le_bytes());
            fnv64_update(&mut hash, &mtime.1.to_le_bytes());
        }
        fnv64_update(&mut hash, &[0]);
    }
    fnv64_update(&mut hash, base_content_hash.as_bytes());
    fnv64_update(&mut hash, &[0]);
    fnv64_update(&mut hash, prefix.as_bytes());
    fnv64_update(&mut hash, &[0]);
    for (name, assignment) in &assignments {
        fnv64_update(&mut hash, name.as_bytes());
        fnv64_update(&mut hash, b"=");
        fnv64_update(&mut hash, assignment.as_bytes());
        fnv64_update(&mut hash, b";");
    }
    let variant_hash = format!("{hash:016x}");

    let target_root = std::env::var("PUYA_BUILD_TARGET_ROOT").ok().map(PathBuf::from);
    let Some(target_root) = target_root else {
        return Err(
            "compile_contract! template-variable substitution requires `PUYA_BUILD_TARGET_ROOT`;              build the parent with `cargo-puya build` (the macro spawns a cached child variant build)."
                .to_string(),
        );
    };
    let variant_dir = target_root
        .join("puya-template-variants")
        .join(normalize_env_component(&input.alias))
        .join(&variant_hash);
    let variant_out = variant_dir.join("out");
    let marker = variant_dir.join(".variant_ok");
    let variant_approval = variant_out.join(format!("{crate_name}.approval.bin"));
    let variant_clear = variant_out.join(format!("{crate_name}.clear.bin"));
    let variant_arc56 = variant_out.join(format!("{crate_name}.arc56.json"));
    if marker.is_file()
        && variant_approval.is_file()
        && variant_clear.is_file()
        && variant_arc56.is_file()
    {
        return Ok((variant_approval, variant_clear, variant_arc56));
    }

    let _ = fs::remove_dir_all(&variant_dir);
    fs::create_dir_all(&variant_dir).map_err(|e| {
        format!(
            "failed to create template variant directory `{}`: {e}",
            variant_dir.display()
        )
    })?;
    let constants_path = variant_dir.join("template_constants.txt");
    let mut constants_text = String::new();
    for (name, line_kind) in &assignments {
        constants_text.push_str(&format!("{name}\t{line_kind}\n"));
    }
    fs::write(&constants_path, constants_text).map_err(|e| {
        format!(
            "failed to write template constants `{}`: {e}",
            constants_path.display()
        )
    })?;

    let cargo_puya = std::env::var("PUYA_CARGO_PUYA_BIN").map_err(|_| {
        "compile_contract! template-variable substitution requires building with `cargo-puya`          (PUYA_CARGO_PUYA_BIN is not set)"
            .to_string()
    })?;
    let backend = std::env::var("PUYA_BUILD_BACKEND").map_err(|_| {
        "compile_contract! template-variable substitution requires PUYA_BUILD_BACKEND".to_string()
    })?;
    let target_spec = std::env::var("PUYA_BUILD_TARGET_SPEC").map_err(|_| {
        "compile_contract! template-variable substitution requires PUYA_BUILD_TARGET_SPEC".to_string()
    })?;
    let toolchain = std::env::var("PUYA_BUILD_TOOLCHAIN").ok();
    let debug_build = std::env::var("PUYA_BUILD_DEBUG").ok().as_deref() == Some("1");
    let offline = std::env::var("PUYA_BUILD_OFFLINE").ok().as_deref() == Some("1");

    let mut cmd = Command::new(&cargo_puya);
    cmd.env("CARGO_TARGET_DIR", variant_dir.join("target"));
    cmd.env("PUYA_TEMPLATE_CONSTANTS_FILE", &constants_path);
    cmd.arg("build");
    if offline {
        cmd.arg("--offline");
    }
    if debug_build {
        cmd.arg("--debug");
    }
    cmd.arg("--manifest-path")
        .arg(manifest)
        .arg("--backend")
        .arg(&backend)
        .arg("--target-spec")
        .arg(&target_spec)
        .arg("--out-dir")
        .arg(&variant_out);
    if let Some(toolchain) = toolchain {
        cmd.arg("--toolchain").arg(toolchain);
    }
    let output = cmd.output().map_err(|e| {
        format!(
            "failed to invoke cargo-puya for child template variant of `{}`: {e}",
            input.alias
        )
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "failed to build child template variant for `{}` ({}):\n{}\n{}",
            input.alias,
            constants_path.display(),
            stdout,
            stderr
        ));
    }
    for path in [&variant_approval, &variant_clear, &variant_arc56] {
        if !path.is_file() {
            return Err(format!(
                "child template variant build for `{}` did not produce `{}`",
                input.alias,
                path.display()
            ));
        }
    }
    fs::write(&marker, &variant_hash).map_err(|e| {
        format!(
            "failed to write template variant marker `{}`: {e}",
            marker.display()
        )
    })?;
    Ok((variant_approval, variant_clear, variant_arc56))
}

fn render_contract_code(input: &ContractInput) -> Result<String, String> {
    let (mut approval_bin, mut clear_bin, mut arc56_path, crate_name, artifact_json_path) =
        resolve_artifact_paths(&input.alias)?;
    let base_arc56_text = fs::read_to_string(&arc56_path).map_err(|e| {
        format!(
            "failed to read child ARC-56 metadata `{}`: {e}",
            arc56_path.display()
        )
    })?;
    let (_, _, base_template_vars) = extract_arc56_metadata(&base_arc56_text)
        .map_err(|e| format!("failed to parse child ARC-56 metadata `{}`: {e}", arc56_path.display()))?;
    if !input.options.template_vars.is_empty() {
        let (variant_approval, variant_clear, variant_arc56) = build_template_variant(
            input,
            &crate_name,
            &artifact_json_path,
            &base_template_vars,
        )?;
        approval_bin = variant_approval;
        clear_bin = variant_clear;
        arc56_path = variant_arc56;
    }
    let approval_bytes = fs::read(&approval_bin)
        .map_err(|e| format!("failed to read child approval bytecode `{}`: {e}", approval_bin.display()))?;
    let clear_bytes = fs::read(&clear_bin)
        .map_err(|e| format!("failed to read child clear bytecode `{}`: {e}", clear_bin.display()))?;
    if approval_bytes.is_empty() {
        return Err(format!(
            "child `{}` approval bytecode `{}` is empty",
            input.alias,
            approval_bin.display()
        ));
    }
    if clear_bytes.is_empty() {
        return Err(format!(
            "child `{}` clear bytecode `{}` is empty",
            input.alias,
            clear_bin.display()
        ));
    }
    let approval_pages = page_ranges(approval_bytes.len());
    let clear_pages = page_ranges(clear_bytes.len());
    if approval_pages.len() > 4 {
        return Err(format!(
            "child `{}` approval program is {} bytes ({} pages); AVM supports at most 4 pages of 4096 bytes (16384 bytes total)",
            input.alias,
            approval_bytes.len(),
            approval_pages.len()
        ));
    }
    if clear_pages.len() > 4 {
        return Err(format!(
            "child `{}` clear program is {} bytes ({} pages); AVM supports at most 4 pages of 4096 bytes",
            input.alias,
            clear_bytes.len(),
            clear_pages.len()
        ));
    }
    let total_len = approval_bytes.len() + clear_bytes.len();
    if total_len > 16384 {
        return Err(format!(
            "child `{}` combined approval+clear programs are {} bytes; AVM supports at most 16384 bytes (ExtraProgramPages max 7)",
            input.alias, total_len
        ));
    }
    let extra_program_pages = if total_len == 0 {
        0u64
    } else {
        ((total_len - 1) / 2048) as u64
    };

    let arc56_text = fs::read_to_string(&arc56_path).map_err(|e| {
        format!(
            "failed to read child ARC-56 metadata `{}`: {e}",
            arc56_path.display()
        )
    })?;
    let (totals, methods, template_vars) = extract_arc56_metadata(&arc56_text)
        .map_err(|e| format!("failed to parse child ARC-56 metadata `{}`: {e}", arc56_path.display()))?;

    let alias_lit = rust_string_lit(&input.alias);
    let crate_lit = rust_string_lit(&crate_name);
    let approval_path_lit = rust_string_lit(&approval_bin.display().to_string());
    let clear_path_lit = rust_string_lit(&clear_bin.display().to_string());

    let method_metadata = methods
        .iter()
        .map(|m| {
            format!(
                "{}\t{}\t{:02x}{:02x}{:02x}{:02x}\t{}\t{}\t{}",
                m.name,
                m.signature,
                m.selector[0],
                m.selector[1],
                m.selector[2],
                m.selector[3],
                m.create_actions.join(","),
                m.call_actions.join(","),
                if m.readonly { 1 } else { 0 },
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let template_metadata = template_vars
        .iter()
        .map(|tv| format!("{}:{}", tv.name, tv.ty))
        .collect::<Vec<_>>()
        .join(";");

    let mut code = String::new();
    code.push_str("#[derive(Copy, Clone)]\n");
    code.push_str(&format!("{}struct {};\n", input.vis, input.marker_name));
    code.push_str(&format!("impl {} {{\n", input.marker_name));
    code.push_str(&format!(
        "    const __PUYA_APPROVAL_SOURCE: &'static [u8] = include_bytes!({});\n",
        approval_path_lit
    ));
    code.push_str(&format!(
        "    const __PUYA_CLEAR_SOURCE: &'static [u8] = include_bytes!({});\n",
        clear_path_lit
    ));
    code.push_str(&format!("    pub const ALIAS: &'static str = {alias_lit};\n"));
    code.push_str(&format!(
        "    pub const CRATE_NAME: &'static str = {crate_lit};\n"
    ));
    code.push_str("    pub const APPROVAL_PROGRAM: &'static [u8] = Self::__PUYA_APPROVAL_SOURCE;\n");
    code.push_str(&format!(
        "    pub const APPROVAL_PROGRAM_LEN: u64 = {}u64;\n",
        approval_bytes.len()
    ));
    for idx in 0..4 {
        let expr = if let Some((start, end)) = approval_pages.get(idx) {
            format!(
                "puya_sdk::compiled::page_slice(Self::__PUYA_APPROVAL_SOURCE, {start}, {end})"
            )
        } else {
            "&[]".to_string()
        };
        code.push_str(&format!(
            "    pub const APPROVAL_PROGRAM_PAGE_{idx}: &'static [u8] = {expr};\n"
        ));
    }
    code.push_str(&format!(
        "    pub const APPROVAL_PROGRAM_PAGE_COUNT: u64 = {}u64;\n",
        approval_pages.len()
    ));
    code.push_str("    pub const CLEAR_STATE_PROGRAM: &'static [u8] = Self::__PUYA_CLEAR_SOURCE;\n");
    code.push_str(&format!(
        "    pub const CLEAR_STATE_PROGRAM_LEN: u64 = {}u64;\n",
        clear_bytes.len()
    ));
    for idx in 0..4 {
        let expr = if let Some((start, end)) = clear_pages.get(idx) {
            format!(
                "puya_sdk::compiled::page_slice(Self::__PUYA_CLEAR_SOURCE, {start}, {end})"
            )
        } else {
            "&[]".to_string()
        };
        code.push_str(&format!(
            "    pub const CLEAR_STATE_PROGRAM_PAGE_{idx}: &'static [u8] = {expr};\n"
        ));
    }
    code.push_str(&format!(
        "    pub const CLEAR_STATE_PROGRAM_PAGE_COUNT: u64 = {}u64;\n",
        clear_pages.len()
    ));
    code.push_str(&format!(
        "    pub const EXTRA_PROGRAM_PAGES: u64 = {extra_program_pages}u64;\n"
    ));
    code.push_str(&format!(
        "    pub const GLOBAL_UINTS: u64 = {}u64;\n",
        totals.global_uints
    ));
    code.push_str(&format!(
        "    pub const GLOBAL_BYTES: u64 = {}u64;\n",
        totals.global_bytes
    ));
    code.push_str(&format!(
        "    pub const LOCAL_UINTS: u64 = {}u64;\n",
        totals.local_uints
    ));
    code.push_str(&format!(
        "    pub const LOCAL_BYTES: u64 = {}u64;\n",
        totals.local_bytes
    ));
    code.push_str(&format!(
        "    pub const METHOD_METADATA: &'static str = {};\n",
        rust_string_lit(&method_metadata)
    ));
    code.push_str(&format!(
        "    pub const TEMPLATE_VARIABLES: &'static str = {};\n",
        rust_string_lit(&template_metadata)
    ));
    code.push_str("    pub const CONTRACT: puya_sdk::compiled::EmbeddedContract<Self> = puya_sdk::compiled::EmbeddedContract::new();\n");

    // Per-method selector constants (for item-form named markers; also generated for local
    // expression markers, though only the hand-returned wrapper exposes them there).
    let mut used_method_const_names: HashSet<String> = HashSet::new();
    for m in &methods {
        let base = sanitize_const_ident(&m.name);
        let mut const_name = format!("METHOD_{base}");
        let mut suffix = 2usize;
        while !used_method_const_names.insert(const_name.clone()) {
            const_name = format!("METHOD_{base}_{suffix}");
            suffix += 1;
        }
        code.push_str(&format!(
            "    pub const {const_name}: &'static [u8; 4] = &[0x{:02x}u8, 0x{:02x}u8, 0x{:02x}u8, 0x{:02x}u8];\n",
            m.selector[0], m.selector[1], m.selector[2], m.selector[3],
        ));
    }

    // Inherent lookup helpers delegating to the trait impl.
    code.push_str("    pub fn method_selector(name: &str) -> ::core::option::Option<puya_sdk::Bytes> {\n        <Self as puya_sdk::compiled::CompiledContract>::method_selector(name)\n    }\n");
    code.push_str("    pub fn template_variable_kind(name: &str) -> ::core::option::Option<puya_sdk::compiled::TemplateVarKind> {\n        <Self as puya_sdk::compiled::CompiledContract>::template_variable_kind(name)\n    }\n");
    code.push_str("}\n");

    code.push_str(&format!(
        "impl puya_sdk::compiled::CompiledContract for {} {{\n",
        input.marker_name
    ));
    code.push_str(&format!(
        "    const ALIAS: &'static str = {};\n",
        rust_string_lit(&input.alias)
    ));
    code.push_str(&format!(
        "    const CRATE_NAME: &'static str = {};\n",
        rust_string_lit(&crate_name)
    ));
    code.push_str(&format!(
        "    const APPROVAL_PROGRAM: &'static [u8] = {}::__PUYA_APPROVAL_SOURCE;\n",
        input.marker_name
    ));
    code.push_str(&format!(
        "    const APPROVAL_PROGRAM_LEN: u64 = {}u64;\n",
        approval_bytes.len()
    ));
    for idx in 0..4 {
        let expr = if let Some((start, end)) = approval_pages.get(idx) {
            format!(
                "puya_sdk::compiled::page_slice({}::__PUYA_APPROVAL_SOURCE, {start}, {end})",
                input.marker_name
            )
        } else {
            "&[]".to_string()
        };
        code.push_str(&format!(
            "    const APPROVAL_PROGRAM_PAGE_{idx}: &'static [u8] = {expr};\n"
        ));
    }
    code.push_str(&format!(
        "    const APPROVAL_PROGRAM_PAGE_COUNT: u64 = {}u64;\n",
        approval_pages.len()
    ));
    code.push_str(&format!(
        "    const CLEAR_STATE_PROGRAM: &'static [u8] = {}::__PUYA_CLEAR_SOURCE;\n",
        input.marker_name
    ));
    code.push_str(&format!(
        "    const CLEAR_STATE_PROGRAM_LEN: u64 = {}u64;\n",
        clear_bytes.len()
    ));
    for idx in 0..4 {
        let expr = if let Some((start, end)) = clear_pages.get(idx) {
            format!(
                "puya_sdk::compiled::page_slice({}::__PUYA_CLEAR_SOURCE, {start}, {end})",
                input.marker_name
            )
        } else {
            "&[]".to_string()
        };
        code.push_str(&format!(
            "    const CLEAR_STATE_PROGRAM_PAGE_{idx}: &'static [u8] = {expr};\n"
        ));
    }
    code.push_str(&format!(
        "    const CLEAR_STATE_PROGRAM_PAGE_COUNT: u64 = {}u64;\n",
        clear_pages.len()
    ));
    code.push_str(&format!(
        "    const EXTRA_PROGRAM_PAGES: u64 = {extra_program_pages}u64;\n"
    ));
    code.push_str(&format!("    const GLOBAL_UINTS: u64 = {}u64;\n", totals.global_uints));
    code.push_str(&format!("    const GLOBAL_BYTES: u64 = {}u64;\n", totals.global_bytes));
    code.push_str(&format!("    const LOCAL_UINTS: u64 = {}u64;\n", totals.local_uints));
    code.push_str(&format!("    const LOCAL_BYTES: u64 = {}u64;\n", totals.local_bytes));
    code.push_str(&format!(
        "    const METHOD_METADATA: &'static str = {};\n",
        rust_string_lit(&method_metadata)
    ));
    code.push_str(&format!(
        "    const TEMPLATE_VARIABLES: &'static str = {};\n",
        rust_string_lit(&template_metadata)
    ));
    code.push_str(&render_method_selector_fn(&methods));
    code.push_str(&render_template_kind_fn(&template_vars));
    code.push_str("}\n");

    if input.expression_form {
        let mut out = String::from("{\n");
        out.push_str(&code);
        out.push_str(&format!(
            "    puya_sdk::compiled::EmbeddedContract::<{}>::new()\n}}",
            input.marker_name
        ));
        Ok(out)
    } else {
        Ok(code)
    }
}

pub fn expand_compile_contract(input: TokenStream) -> TokenStream {
    match parse_input(input).and_then(|parsed| render_contract_code(&parsed)) {
        Ok(code) => code.parse().expect("valid compiled contract expansion"),
        Err(msg) => compile_err(&msg),
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arc56_methods_schema_and_template_variables() {
        let arc56 = r#"{
            "name": "Child",
            "structs": {
                "Payload": [
                    { "name": "a", "type": "uint64" },
                    { "name": "b", "type": "string" }
                ]
            },
            "methods": [
                {
                    "name": "create",
                    "args": [
                        { "type": "string", "name": "greeting" },
                        { "type": "Payload[]", "name": "payloads" }
                    ],
                    "returns": { "type": "uint64" },
                    "actions": { "create": ["NoOp"], "call": [] },
                    "readonly": false
                }
            ],
            "state": {
                "schema": {
                    "global": { "ints": 2, "bytes": 1 },
                    "local": { "ints": 3, "bytes": 4 }
                }
            },
            "templateVariables": {
                "GREETING": { "type": "AVMBytes" },
                "NUM": { "type": "AVMUint64" }
            }
        }"#;
        let (totals, methods, tmpl) = extract_arc56_metadata(arc56).expect("parse arc56");
        assert_eq!(totals.global_uints, 2);
        assert_eq!(totals.global_bytes, 1);
        assert_eq!(totals.local_uints, 3);
        assert_eq!(totals.local_bytes, 4);
        assert_eq!(methods.len(), 1);
        assert_eq!(methods[0].name, "create");
        assert_eq!(
            methods[0].signature,
            "create(string,(uint64,string)[])uint64"
        );
        assert_eq!(
            methods[0].selector,
            arc4_selector("create(string,(uint64,string)[])uint64")
        );
        assert_eq!(methods[0].create_actions, vec!["NoOp".to_string()]);
        assert_eq!(tmpl.len(), 2);
        assert_eq!(tmpl[0].name, "GREETING");
        assert_eq!(tmpl[0].ty, "AVMBytes");
        assert_eq!(tmpl[1].name, "NUM");
        assert_eq!(tmpl[1].ty, "AVMUint64");
    }

    #[test]
    fn template_var_classification_keeps_typed_diagnostics() {
        let arc56 = r#"{
            "name": "Child",
            "templateVariables": {
                "CALLER": { "type": "address" },
                "GREETING": { "type": "string" },
                "NATIVE_INT": { "type": "AVMUint64" },
                "TYPED_INT": { "type": "uint64" },
                "BYTES32": { "type": "byte[32]" }
            }
        }"#;
        let (_, _, tmpl) = extract_arc56_metadata(arc56).expect("parse arc56");
        let types: BTreeMap<&str, &str> = tmpl
            .iter()
            .map(|tv| (tv.name.as_str(), tv.ty.as_str()))
            .collect();
        assert_eq!(types["CALLER"], "address");
        assert_eq!(types["GREETING"], "string");
        assert_eq!(types["NATIVE_INT"], "AVMUint64");
        assert_eq!(types["TYPED_INT"], "uint64");
        assert_eq!(types["BYTES32"], "byte[32]");
        assert!(is_avm_uint64_template_type("AVMUint64"));
        assert!(!is_avm_uint64_template_type("uint64"));
        assert!(!is_avm_uint64_template_type("address"));

        let (_, line) = resolve_template_variable(
            "CALLER",
            &TemplateValueLit::Bytes(vec![0xab, 0xcd]),
            "TMPL_",
            &tmpl,
        )
        .expect("address template var substitutes as bytes");
        assert_eq!(line, "bytes\tabcd");
        let (_, line) = resolve_template_variable(
            "NATIVE_INT",
            &TemplateValueLit::Int(7),
            "TMPL_",
            &tmpl,
        )
        .expect("AVMUint64 template var substitutes as int");
        assert_eq!(line, "int\t7");

        let err = resolve_template_variable(
            "CALLER",
            &TemplateValueLit::Int(1),
            "TMPL_",
            &tmpl,
        )
        .expect_err("address var with int literal should fail");
        assert!(err.contains("has type address"), "{err}");
        let err = resolve_template_variable(
            "TYPED_INT",
            &TemplateValueLit::Int(1),
            "TMPL_",
            &tmpl,
        )
        .expect_err("non-AVMUint64 typed var remains on bytes path");
        assert!(err.contains("has type uint64"), "{err}");

        let rendered = render_template_kind_fn(&tmpl);
        assert!(rendered.contains("TemplateVarKind::Uint64"));
        assert!(rendered.contains("TemplateVarKind::Bytes"));
    }

    #[test]
    fn page_ranges_splits_at_4096_bytes() {
        assert_eq!(page_ranges(0), Vec::<(usize, usize)>::new());
        assert_eq!(page_ranges(1), vec![(0, 1)]);
        assert_eq!(page_ranges(4096), vec![(0, 4096)]);
        assert_eq!(page_ranges(4097), vec![(0, 4096), (4096, 4097)]);
        assert_eq!(
            page_ranges(9000),
            vec![(0, 4096), (4096, 8192), (8192, 9000)]
        );
    }
}
