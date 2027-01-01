//! TokenTree-based parser and code generator for `#[puya_macros::packed]` and
//! `#[puya_macros::contract]` (struct storage initialization + ARC-4 dispatch router).

use proc_macro::{Delimiter, Group, Punct, Spacing, TokenStream, TokenTree};

use crate::sha512_256::arc4_selector;

pub(crate) fn compile_err(msg: &str) -> TokenStream {
    let escaped = msg.replace('\\', "\\\\").replace('"', "\\\"");
    format!("compile_error!(\"{escaped}\");")
        .parse()
        .expect("valid compile_error")
}

/// Converts a slice of `TokenTree` back into a clean Rust source string.
pub(crate) fn tokens_to_string(tokens: &[TokenTree]) -> String {
    let mut ts = TokenStream::new();
    ts.extend(tokens.iter().cloned());
    ts.to_string()
}

/// Returns the canonical field/argument name for an identifier token, stripping a leading
/// raw-identifier prefix (`r#type` -> `type`). Use the original token spelling wherever a
/// Rust binding/field identifier is emitted, and this canonical name for names generated as
/// identifiers with a prefix/suffix or emitted as metadata (ARC-56 field/key names).
pub(crate) fn strip_raw_ident(ident: &str) -> &str {
    ident.strip_prefix("r#").unwrap_or(ident)
}

/// Extracts a string literal value (stripping quotes and unescaping basic escapes).
pub(crate) fn parse_string_lit(tt: &TokenTree) -> Option<String> {
    let TokenTree::Literal(lit) = tt else {
        return None;
    };
    let s = lit.to_string();
    if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
        Some(s[1..s.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\"))
    } else {
        None
    }
}

/// Parses an attribute like `#[name]` or `#[path::name(...)]`, returning
/// `(last_segment_name, optional_paren_inner_tokens)`.
pub(crate) fn parse_outer_attr(tokens: &[TokenTree], idx: usize) -> Option<(String, Option<Vec<TokenTree>>, usize)> {
    if idx + 1 >= tokens.len() {
        return None;
    }
    if !matches!(&tokens[idx], TokenTree::Punct(p) if p.as_char() == '#') {
        return None;
    }
    let TokenTree::Group(g) = &tokens[idx + 1] else {
        return None;
    };
    if g.delimiter() != Delimiter::Bracket {
        return None;
    }
    let inner: Vec<TokenTree> = g.stream().into_iter().collect();
    if inner.is_empty() {
        return None;
    }

    // Walk path segments separated by `::`.
    let mut pos = 0;
    let mut last_ident = String::new();
    while pos < inner.len() {
        if let TokenTree::Ident(id) = &inner[pos] {
            last_ident = id.to_string();
            pos += 1;
            if pos + 1 < inner.len()
                && matches!(&inner[pos], TokenTree::Punct(p) if p.as_char() == ':')
                && matches!(&inner[pos + 1], TokenTree::Punct(p) if p.as_char() == ':')
            {
                pos += 2;
                continue;
            }
            break;
        } else {
            return None;
        }
    }

    if last_ident.is_empty() {
        return None;
    }

    let args = if pos < inner.len() {
        if let TokenTree::Group(arg_group) = &inner[pos]
            && arg_group.delimiter() == Delimiter::Parenthesis
        {
            Some(arg_group.stream().into_iter().collect())
        } else {
            None
        }
    } else {
        None
    };

    Some((last_ident, args, idx + 2))
}

#[derive(Clone, Debug)]
pub(crate) enum AttrVal {
    Flag,
    Str(String),
    List(Vec<String>),
    Nested(Vec<(String, Option<String>)>),
}

/// Parses comma-separated flags, `key = "val"`, `key = [a, b]`, and `key(k = v, ...)` items.
pub(crate) fn parse_attr_items(args: &[TokenTree]) -> Vec<(String, AttrVal)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if matches!(&args[i], TokenTree::Punct(p) if p.as_char() == ',') {
            i += 1;
            continue;
        }
        if let TokenTree::Ident(key) = &args[i] {
            let key_str = key.to_string();
            i += 1;
            if i + 1 < args.len()
                && matches!(&args[i], TokenTree::Punct(p) if p.as_char() == '=')
            {
                match &args[i + 1] {
                    TokenTree::Group(g) if g.delimiter() == Delimiter::Bracket => {
                        let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                        let mut items = Vec::new();
                        for chunk in split_top_level_commas(&inner) {
                            if let Some(first) = chunk.first() {
                                let s = parse_string_lit(first)
                                    .unwrap_or_else(|| tokens_to_string(&chunk));
                                items.push(s);
                            }
                        }
                        out.push((key_str, AttrVal::List(items)));
                    }
                    other => {
                        let val = parse_string_lit(other).unwrap_or_else(|| other.to_string());
                        out.push((key_str, AttrVal::Str(val)));
                    }
                }
                i += 2;
            } else if i < args.len()
                && let TokenTree::Group(g) = &args[i]
                && g.delimiter() == Delimiter::Parenthesis
            {
                let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                out.push((key_str, AttrVal::Nested(parse_attr_kv(&inner))));
                i += 1;
            } else {
                out.push((key_str, AttrVal::Flag));
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Parses comma-separated flags and `key = "value"` pairs inside attribute parentheses.
fn parse_attr_kv(args: &[TokenTree]) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if matches!(&args[i], TokenTree::Punct(p) if p.as_char() == ',') {
            i += 1;
            continue;
        }
        if let TokenTree::Ident(key) = &args[i] {
            let key_str = key.to_string();
            i += 1;
            if i + 1 < args.len()
                && matches!(&args[i], TokenTree::Punct(p) if p.as_char() == '=')
            {
                let val = parse_string_lit(&args[i + 1]).or_else(|| Some(args[i + 1].to_string()));
                out.push((key_str, val));
                i += 2;
            } else {
                out.push((key_str, None));
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Splits a token slice by top-level commas (outside angle brackets `<>`).
pub(crate) fn split_top_level_commas(tokens: &[TokenTree]) -> Vec<Vec<TokenTree>> {
    let mut parts = Vec::new();
    let mut current = Vec::new();
    let mut angle_depth: usize = 0;

    for tt in tokens {
        match tt {
            TokenTree::Punct(p) if p.as_char() == '<' => {
                angle_depth += 1;
                current.push(tt.clone());
            }
            TokenTree::Punct(p) if p.as_char() == '>' => {
                angle_depth = angle_depth.saturating_sub(1);
                current.push(tt.clone());
            }
            TokenTree::Punct(p) if p.as_char() == ',' && angle_depth == 0 => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(tt.clone()),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

/// Expands `#[puya_macros::packed]` on a struct:
/// - Attaches `#[doc(alias = "__puya_packed")]` so `rustc_codegen_puya` lowers the struct
///   to packed AVM `bytes` (`extract`/`extract_uint64`/`replace3`).
/// - Generates `impl puya_sdk::Packable`, `impl puya_sdk::StateValue`, and `impl puya_sdk::Arc4Codec`.
pub fn expand_packed(item: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = item.clone().into_iter().collect();

    // Locate `struct <Name> { <fields> }`.
    let Some(struct_pos) = tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "struct"))
    else {
        return compile_err("#[puya_macros::packed] can only be applied to a `struct`");
    };

    let Some(TokenTree::Ident(struct_name)) = tokens.get(struct_pos + 1) else {
        return compile_err("#[puya_macros::packed] expected a struct name");
    };
    let name_str = struct_name.to_string();

    // Find the `{ ... }` field block.
    let Some(body_group) = tokens[struct_pos + 2..].iter().find_map(|tt| match tt {
        TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => Some(g),
        _ => None,
    }) else {
        return compile_err("#[puya_macros::packed] requires a struct with named fields `{ ... }`");
    };

    let body_tokens: Vec<TokenTree> = body_group.stream().into_iter().collect();
    let field_chunks = split_top_level_commas(&body_tokens);
    let mut field_tys: Vec<String> = Vec::new();

    for chunk in field_chunks {
        // Strip leading attributes & visibility (`pub`, `pub(...)`), then expect `ident : Type`.
        let mut i = 0;
        while i < chunk.len() {
            if let Some((_, _, next)) = parse_outer_attr(&chunk, i) {
                i = next;
                continue;
            }
            if matches!(&chunk[i], TokenTree::Ident(id) if id.to_string() == "pub") {
                i += 1;
                if i < chunk.len() && matches!(&chunk[i], TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis) {
                    i += 1;
                }
                continue;
            }
            break;
        }
        // Expect `field_name : field_ty...`
        if i + 2 >= chunk.len()
            || !matches!(&chunk[i], TokenTree::Ident(_))
            || !matches!(&chunk[i + 1], TokenTree::Punct(p) if p.as_char() == ':')
        {
            return compile_err("#[puya_macros::packed] could not parse struct field");
        }
        let ty_str = tokens_to_string(&chunk[i + 2..]);
        field_tys.push(ty_str);
    }

    let mut len_expr = String::from("0u64");
    for ty in &field_tys {
        len_expr.push_str(&format!(" + <{ty} as puya_sdk::Packable>::ENCODED_LEN"));
    }

    let mut out: TokenStream = "#[doc(alias = \"__puya_packed\")]\n"
        .parse()
        .expect("valid attr");
    out.extend(item);

    let impls = format!(
        r#"
impl puya_sdk::Packable for {name_str} {{
    const ENCODED_LEN: u64 = {len_expr};

    #[inline(always)]
    fn to_bytes(self) -> puya_sdk::Bytes {{
        puya_sdk::intrinsics::pack_to_bytes(self)
    }}

    #[inline(always)]
    fn from_bytes(bytes: puya_sdk::Bytes) -> Self {{
        puya_sdk::assert(bytes.len() == Self::ENCODED_LEN);
        puya_sdk::intrinsics::unpack_from_bytes(bytes)
    }}

    #[inline(always)]
    fn from_bytes_unchecked(bytes: puya_sdk::Bytes) -> Self {{
        puya_sdk::intrinsics::unpack_from_bytes(bytes)
    }}
}}

impl puya_sdk::StateValue for {name_str} {{
    #[inline(always)]
    fn global_get(key: puya_sdk::Bytes) -> Self {{
        puya_sdk::intrinsics::unpack_from_bytes(puya_sdk::intrinsics::app_global_get_bytes(key))
    }}

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: puya_sdk::Bytes) -> (Self, bool) {{
        let (raw, exists) = puya_sdk::intrinsics::app_global_get_ex_bytes(app_id, key);
        if exists {{
            (puya_sdk::intrinsics::unpack_from_bytes(raw), true)
        }} else {{
            (puya_sdk::intrinsics::unpack_from_bytes(puya_sdk::Bytes::bzero(<Self as puya_sdk::Packable>::ENCODED_LEN)), false)
        }}
    }}

    #[inline(always)]
    fn global_put(key: puya_sdk::Bytes, val: Self) {{
        puya_sdk::intrinsics::app_global_put_bytes(key, puya_sdk::intrinsics::pack_to_bytes(val));
    }}

    #[inline(always)]
    fn local_get<A: puya_sdk::LocalAccount>(account: A, key: puya_sdk::Bytes) -> Self {{
        puya_sdk::intrinsics::unpack_from_bytes(account.local_get_bytes(key))
    }}

    #[inline(always)]
    fn local_get_ex<A: puya_sdk::LocalAccount>(account: A, app_id: u64, key: puya_sdk::Bytes) -> (Self, bool) {{
        let (raw, exists) = account.local_get_ex_bytes(app_id, key);
        if exists {{
            (puya_sdk::intrinsics::unpack_from_bytes(raw), true)
        }} else {{
            (puya_sdk::intrinsics::unpack_from_bytes(puya_sdk::Bytes::bzero(<Self as puya_sdk::Packable>::ENCODED_LEN)), false)
        }}
    }}

    #[inline(always)]
    fn local_put<A: puya_sdk::LocalAccount>(account: A, key: puya_sdk::Bytes, val: Self) {{
        account.local_put_bytes(key, puya_sdk::intrinsics::pack_to_bytes(val));
    }}
}}

impl puya_sdk::Arc4Codec for {name_str} {{
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = <Self as puya_sdk::Packable>::ENCODED_LEN;

    #[inline(always)]
    #[allow(unused_assignments)]
    fn arc4_decode(bytes: puya_sdk::Bytes) -> Self {{
        <Self as puya_sdk::Packable>::from_bytes(bytes)
    }}

    #[inline(always)]
    #[allow(unused_assignments)]
    fn arc4_decode_unchecked(bytes: puya_sdk::Bytes) -> Self {{
        puya_sdk::intrinsics::unpack_from_bytes(bytes)
    }}

    #[inline(always)]
    #[allow(unused_assignments)]
    fn arc4_encode(self) -> puya_sdk::Bytes {{
        <Self as puya_sdk::Packable>::to_bytes(self)
    }}

    #[inline(always)]
    fn arc4_default() -> Self {{
        puya_sdk::intrinsics::unpack_from_bytes(puya_sdk::Bytes::bzero(Self::FIXED_LEN))
    }}
}}

impl puya_sdk::AvmSize for {name_str} {{
    const SIZE: u64 = <Self as puya_sdk::Packable>::ENCODED_LEN;
}}
"#
    );

    let impl_ts: TokenStream = impls.parse().expect("valid packed impls");
    out.extend(impl_ts);
    out
}

/// Expands `puya_macros::selector!("sig")` into `&[0xAA, 0xBB, 0xCC, 0xDD]`.
pub fn expand_selector(input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let Some(sig) = tokens.first().and_then(parse_string_lit) else {
        return compile_err("selector!(\"...\") requires a string literal ARC-4 signature");
    };
    let [s0, s1, s2, s3] = arc4_selector(&sig);
    format!("&[0x{s0:02x}u8, 0x{s1:02x}u8, 0x{s2:02x}u8, 0x{s3:02x}u8]")
        .parse()
        .expect("valid selector literal")
}

/// Conservative syntactic check for fields whose ARC-4 encoding is always dynamic.
/// Dynamic six-field structs are safe candidates for automatic inlining because inlining
/// lets downstream validation/encode passes fold decode->encode round trips; static
/// six-field codecs stay outlined on their (potentially repeatedly called) decode/encode
/// paths to avoid cloning fixed field extraction at every call site.
fn arc4_field_ty_looks_dynamic(ty: &str) -> bool {
    let compact: String = ty.chars().filter(|c| !c.is_whitespace()).collect();
    const EXACT_DYNAMIC_NAMES: &[&str] = &[
        "String",
        "NativeString",
        "Bytes",
        "DynamicBytes",
        "BigUInt",
    ];
    const DYNAMIC_GENERIC_NAMES: &[&str] = &["Array", "DynamicArray", "ImmutableArray"];
    let matches_name = |name: &str| {
        compact == name
            || compact
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with("::"))
            || compact
                .strip_suffix(name)
                .is_some_and(|rest| rest.ends_with("::"))
    };
    let matches_generic = |name: &str| {
        compact
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('<'))
            || compact.contains(&format!("::{name}<"))
    };
    EXACT_DYNAMIC_NAMES.iter().any(|name| matches_name(name))
        || DYNAMIC_GENERIC_NAMES.iter().any(|name| matches_generic(name))
}

/// Expands `#[puya_macros::arc4_struct]` on a struct with named fields:
/// - Attaches `#[doc(alias = "__puya_arc4_struct")]` for ARC-56 metadata & cross-module disambiguation.
/// - Generates exact ARC-4 `Arc4Codec` (consecutive `bool` bit-packing, static + dynamic
///   head/tail offset encoding & strict decoding), `StateValue`, `Packable`, `AvmSize`,
///   and compile-time `offset_<field>` byte offset constants for >4 KB box field access.
/// - Supports raw identifier fields such as `pub r#type: u8`: Rust field references use the
///   raw spelling while generated names (`offset_type`, `field_type`) and ARC-56 metadata
///   use the canonical name (`type`).
pub fn expand_arc4_struct(item: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = item.clone().into_iter().collect();

    let Some(struct_pos) = tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "struct"))
    else {
        return compile_err("#[puya_macros::arc4_struct] can only be applied to a `struct`");
    };

    let Some(TokenTree::Ident(struct_name)) = tokens.get(struct_pos + 1) else {
        return compile_err("#[puya_macros::arc4_struct] expected a struct name");
    };
    let name_str = struct_name.to_string();

    // Extract visibility preceding `struct` (e.g. `pub` or `pub(crate)`), skipping outer attrs.
    let mut vis_str = String::new();
    let mut vpos = 0;
    while vpos < struct_pos {
        if let Some((_, _, next)) = parse_outer_attr(&tokens, vpos) {
            vpos = next;
            continue;
        }
        vis_str = tokens_to_string(&tokens[vpos..struct_pos]);
        break;
    }

    let Some(body_group) = tokens[struct_pos + 2..].iter().find_map(|tt| match tt {
        TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => Some(g),
        _ => None,
    }) else {
        return compile_err("#[puya_macros::arc4_struct] requires a struct with named fields `{ ... }`");
    };

    let body_tokens: Vec<TokenTree> = body_group.stream().into_iter().collect();
    let field_chunks = split_top_level_commas(&body_tokens);
    // (Rust field spelling, canonical field name, field type)
    let mut fields: Vec<(String, String, String)> = Vec::new();

    for chunk in field_chunks {
        let mut i = 0;
        while i < chunk.len() {
            if let Some((_, _, next)) = parse_outer_attr(&chunk, i) {
                i = next;
                continue;
            }
            if matches!(&chunk[i], TokenTree::Ident(id) if id.to_string() == "pub") {
                i += 1;
                if i < chunk.len()
                    && matches!(&chunk[i], TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis)
                {
                    i += 1;
                }
                continue;
            }
            break;
        }
        if i + 2 >= chunk.len()
            || !matches!(&chunk[i], TokenTree::Ident(_))
            || !matches!(&chunk[i + 1], TokenTree::Punct(p) if p.as_char() == ':')
        {
            return compile_err("#[puya_macros::arc4_struct] could not parse struct field");
        }
        let rust_name = chunk[i].to_string();
        let name = strip_raw_ident(&rust_name).to_string();
        let fty = tokens_to_string(&chunk[i + 2..]);
        fields.push((rust_name, name, fty));
    }

    let n = fields.len();
    let mut is_dyn_expr = String::from("false");
    let mut spec_entries = String::new();
    for (_, _, ty) in &fields {
        is_dyn_expr.push_str(&format!(" || <{ty} as puya_sdk::Arc4Codec>::IS_DYNAMIC"));
        spec_entries.push_str(&format!(
            "(<{ty} as puya_sdk::Arc4Codec>::IS_DYNAMIC, <{ty} as puya_sdk::Arc4Codec>::IS_BOOL, <{ty} as puya_sdk::Arc4Codec>::FIXED_LEN), "
        ));
    }

    // Generate compile-time layout table `LAYOUT: ([(u64, u64); N], u64)` -> ([(byte_off, bit_off); N], head_len).
    let mut offset_consts = String::new();
    for (idx, (_, fname, _)) in fields.iter().enumerate() {
        offset_consts.push_str(&format!(
            "    #[allow(non_upper_case_globals)]\n    pub const offset_{fname}: u64 = Self::__PUYA_LAYOUT.0[{idx}].0;\n"
        ));
    }

    // Validation body and default constructor field expressions.
    let mut validate_field_stmts = String::new();
    let mut default_struct_fields = String::new();
    for (idx, (rust_name, _, ty)) in fields.iter().enumerate() {
        default_struct_fields.push_str(&format!(
            "            {rust_name}: <{ty} as puya_sdk::Arc4Codec>::arc4_default(),\n"
        ));
        validate_field_stmts.push_str(&format!(
            r#"
        if <{ty} as puya_sdk::Arc4Codec>::IS_DYNAMIC {{
            let __head_off = Self::__PUYA_LAYOUT.0[{idx}].0;
            let __start = bytes.extract_u16(__head_off) as u64;
            puya_sdk::assert(__start == __expected_tail);
            let __next_dyn_head = Self::__PUYA_NEXT_DYN[{idx}];
            let __end = if __next_dyn_head == u64::MAX {{
                __total_len
            }} else {{
                bytes.extract_u16(__next_dyn_head) as u64
            }};
            __expected_tail = __end;
            <{ty} as puya_sdk::Arc4Codec>::arc4_validate(bytes.substring(__start, __end));
        }}
"#
        ));
    }

    let mut out: TokenStream = "#[doc(alias = \"__puya_arc4_struct\")]\n"
        .parse()
        .expect("valid attr");
    out.extend(item);

    // Generate composable >4 KB BoxView field accessors and trailing-dynamic-offset resize hooks.
    let mut box_hook_defs = String::new();
    let mut box_ext_sigs = String::new();
    let mut box_ext_view_impls = String::new();
    let mut box_ext_statebox_impls = String::new();
    for (idx, (_, fname, ty)) in fields.iter().enumerate() {
        let hook_name = format!("__PuyaBoxHook_{name_str}_{idx}");
        let mut grow_updates = String::new();
        let mut shrink_updates = String::new();
        for (j, (_, _, trailing_ty)) in fields.iter().enumerate().skip(idx + 1) {
            grow_updates.push_str(&format!(
                "        if <{trailing_ty} as puya_sdk::Arc4Codec>::IS_DYNAMIC {{\n            puya_sdk::storage::box_update_offset_inc(key, self.struct_base + {name_str}::__PUYA_LAYOUT.0[{j}].0, delta);\n        }}\n"
            ));
            shrink_updates.push_str(&format!(
                "        if <{trailing_ty} as puya_sdk::Arc4Codec>::IS_DYNAMIC {{\n            puya_sdk::storage::box_update_offset_dec(key, self.struct_base + {name_str}::__PUYA_LAYOUT.0[{j}].0, delta);\n        }}\n"
            ));
        }
        box_hook_defs.push_str(&format!(
            r#"
#[doc(hidden)]
#[allow(non_camel_case_types)]
#[derive(Copy, Clone)]
{vis_str} struct {hook_name}<P> {{
    pub parent: P,
    pub struct_base: u64,
}}

impl<P: puya_sdk::BoxResizeHook> puya_sdk::BoxResizeHook for {hook_name}<P> {{
    const IS_ROOT: bool = false;

    #[inline(always)]
    #[allow(unused_variables)]
    fn on_grow(self, key: puya_sdk::Bytes, delta: u64) {{
{grow_updates}        self.parent.on_grow(key, delta);
    }}

    #[inline(always)]
    #[allow(unused_variables)]
    fn on_shrink(self, key: puya_sdk::Bytes, delta: u64) {{
{shrink_updates}        self.parent.on_shrink(key, delta);
    }}
}}
"#
        ));

        box_ext_sigs.push_str(&format!(
            "    fn field_{fname}(self) -> puya_sdk::BoxView<{ty}, K, {hook_name}<H>>;\n"
        ));
        box_ext_view_impls.push_str(&format!(
            r#"
    #[inline(always)]
    fn field_{fname}(self) -> puya_sdk::BoxView<{ty}, K, {hook_name}<H>> {{
        let __off = if <{ty} as puya_sdk::Arc4Codec>::IS_DYNAMIC {{
            if {name_str}::__PUYA_IS_FIRST_DYN[{idx}] {{
                self.offset + {name_str}::HEAD_LEN
            }} else {{
                puya_sdk::storage::box_dynamic_field_offset(
                    self.key.key_bytes(),
                    self.offset,
                    {name_str}::__PUYA_LAYOUT.0[{idx}].0,
                )
            }}
        }} else {{
            self.offset + {name_str}::__PUYA_LAYOUT.0[{idx}].0
        }};
        puya_sdk::BoxView::new_with_bit(
            self.key,
            __off,
            {name_str}::__PUYA_LAYOUT.0[{idx}].1,
            {hook_name} {{
                parent: self.hook,
                struct_base: self.offset,
            }},
        )
    }}
"#
        ));
        box_ext_statebox_impls.push_str(&format!(
            r#"
    #[inline(always)]
    fn field_{fname}(self) -> puya_sdk::BoxView<{ty}, K, {hook_name}<puya_sdk::RootHook>> {{
        self.as_view().field_{fname}()
    }}
"#
        ));
    }

    // Six-field structs are commonly reused configuration/tuple payloads where the
    // generated ARC-4 head/tail layout validation + encode/decode bodies expand to a
    // large amount of repeated instruction sequences. Keep static six-field codecs as
    // outlined subroutines on encode/decode paths so Rust MIR does not clone the whole
    // codec into every call site; let validation (a cheap length assertion) and dynamic
    // six-field codecs stay on the automatic inlining path so single-use decode->encode
    // round trips can fold without leaving call overhead. Smaller structs stay fully
    // inline, and larger/complex structs stay inline because outlining them adds runtime
    // call/argument overhead that can push large deployment/action paths over their
    // opcode budget.
    let has_dynamic_field = fields
        .iter()
        .any(|(_, _, ty)| arc4_field_ty_looks_dynamic(ty));
    let (enc_attr, dec_attr, val_attr) = if n == 6 {
        if has_dynamic_field {
            ("", "", "")
        } else {
            ("#[inline(never)]", "#[inline(never)]", "")
        }
    } else {
        ("#[inline(always)]", "#[inline(always)]", "#[inline(always)]")
    };
    let impls = format!(
        r#"
impl {name_str} {{
    const __PUYA_SPECS: [(bool, bool, u64); {n}] = [{spec_entries}];
    const __PUYA_LAYOUT: ([(u64, u64); {n}], u64) = puya_sdk::arc4::compute_arc4_head_layout(&Self::__PUYA_SPECS);
    const __PUYA_NEXT_DYN: [u64; {n}] = puya_sdk::arc4::compute_arc4_next_dyn(&Self::__PUYA_SPECS, &Self::__PUYA_LAYOUT.0);
    const __PUYA_IS_FIRST_DYN: [bool; {n}] = puya_sdk::arc4::compute_arc4_is_first_dyn(&Self::__PUYA_SPECS);
    pub const HEAD_LEN: u64 = Self::__PUYA_LAYOUT.1;
    pub const ENCODED_SIZE: u64 = <Self as puya_sdk::Arc4Codec>::FIXED_LEN;
{offset_consts}
    #[inline(always)]
    pub fn zeroed() -> Self {{
        <Self as puya_sdk::Arc4Codec>::arc4_decode(puya_sdk::Bytes::bzero(<Self as puya_sdk::Arc4Codec>::FIXED_LEN))
    }}

    #[inline(always)]
    pub fn to_bytes(self) -> puya_sdk::Bytes {{
        <Self as puya_sdk::Arc4Codec>::arc4_encode(self)
    }}

    #[inline(always)]
    pub fn from_bytes(bytes: puya_sdk::Bytes) -> Self {{
        <Self as puya_sdk::Arc4Codec>::arc4_decode(bytes)
    }}

    #[inline(always)]
    pub fn from_bytes_unchecked(bytes: puya_sdk::Bytes) -> Self {{
        <Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(bytes)
    }}

    #[inline(always)]
    pub fn validate(self) {{
        <Self as puya_sdk::Arc4Codec>::arc4_validate(<Self as puya_sdk::Arc4Codec>::arc4_encode(self));
    }}
}}

impl puya_sdk::Arc4Codec for {name_str} {{
    const IS_DYNAMIC: bool = {is_dyn_expr};
    const FIXED_LEN: u64 = if Self::IS_DYNAMIC {{ 0 }} else {{ {name_str}::HEAD_LEN }};
    const IS_BOOL: bool = false;

    {enc_attr}
    #[allow(unused_assignments, unused_mut, unused_variables)]
    fn arc4_encode(self) -> puya_sdk::Bytes {{
        puya_sdk::intrinsics::arc4_encode_bridge(self)
    }}

    #[inline(always)]
    #[allow(unused_assignments, unused_mut, unused_variables)]
    fn arc4_decode(bytes: puya_sdk::Bytes) -> Self {{
        <Self as puya_sdk::Arc4Codec>::arc4_validate(bytes);
        <Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(bytes)
    }}

    {dec_attr}
    #[allow(unused_assignments, unused_mut, unused_variables)]
    fn arc4_decode_unchecked(bytes: puya_sdk::Bytes) -> Self {{
        puya_sdk::intrinsics::arc4_decode_bridge::<Self>(bytes)
    }}

    #[inline(always)]
    fn arc4_default() -> Self {{
        Self {{
{default_struct_fields}        }}
    }}

    {val_attr}
    #[allow(unused_assignments, unused_mut, unused_variables)]
    fn arc4_validate(bytes: puya_sdk::Bytes) {{
        let __total_len = bytes.len();
        if !<Self as puya_sdk::Arc4Codec>::IS_DYNAMIC {{
            puya_sdk::assert(__total_len == Self::HEAD_LEN);
            return;
        }}
        puya_sdk::assert(__total_len >= Self::HEAD_LEN);
        let mut __expected_tail: u64 = Self::HEAD_LEN;
{validate_field_stmts}
    }}
}}

impl puya_sdk::Packable for {name_str} {{
    const ENCODED_LEN: u64 = <Self as puya_sdk::Arc4Codec>::FIXED_LEN;

    #[inline(always)]
    fn to_bytes(self) -> puya_sdk::Bytes {{
        <Self as puya_sdk::Arc4Codec>::arc4_encode(self)
    }}

    #[inline(always)]
    fn from_bytes(bytes: puya_sdk::Bytes) -> Self {{
        <Self as puya_sdk::Arc4Codec>::arc4_decode(bytes)
    }}

    #[inline(always)]
    fn from_bytes_unchecked(bytes: puya_sdk::Bytes) -> Self {{
        <Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(bytes)
    }}
}}

impl puya_sdk::StateValue for {name_str} {{
    #[inline(always)]
    fn global_get(key: puya_sdk::Bytes) -> Self {{
        <Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(puya_sdk::intrinsics::app_global_get_bytes(key))
    }}

    #[inline(always)]
    fn global_get_ex(app_id: u64, key: puya_sdk::Bytes) -> (Self, bool) {{
        let (raw, exists) = puya_sdk::intrinsics::app_global_get_ex_bytes(app_id, key);
        if exists {{
            (<Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(raw), true)
        }} else {{
            (<Self as puya_sdk::Arc4Codec>::arc4_default(), false)
        }}
    }}

    #[inline(always)]
    fn global_put(key: puya_sdk::Bytes, val: Self) {{
        puya_sdk::intrinsics::app_global_put_bytes(key, <Self as puya_sdk::Arc4Codec>::arc4_encode(val));
    }}

    #[inline(always)]
    fn global_get_checked(key: puya_sdk::Bytes) -> Self {{
        let (raw, exists) = puya_sdk::intrinsics::app_global_get_ex_bytes(0, key);
        puya_sdk::assert(exists);
        <Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(raw)
    }}

    #[inline(always)]
    fn local_get_checked<A: puya_sdk::LocalAccount>(account: A, key: puya_sdk::Bytes) -> Self {{
        let (raw, exists) = account.local_get_ex_bytes(0, key);
        puya_sdk::assert(exists);
        <Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(raw)
    }}

    #[inline(always)]
    fn local_get<A: puya_sdk::LocalAccount>(account: A, key: puya_sdk::Bytes) -> Self {{
        <Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(account.local_get_bytes(key))
    }}

    #[inline(always)]
    fn local_get_ex<A: puya_sdk::LocalAccount>(account: A, app_id: u64, key: puya_sdk::Bytes) -> (Self, bool) {{
        let (raw, exists) = account.local_get_ex_bytes(app_id, key);
        if exists {{
            (<Self as puya_sdk::Arc4Codec>::arc4_decode_unchecked(raw), true)
        }} else {{
            (<Self as puya_sdk::Arc4Codec>::arc4_default(), false)
        }}
    }}

    #[inline(always)]
    fn local_put<A: puya_sdk::LocalAccount>(account: A, key: puya_sdk::Bytes, val: Self) {{
        account.local_put_bytes(key, <Self as puya_sdk::Arc4Codec>::arc4_encode(val));
    }}
}}

impl puya_sdk::AvmSize for {name_str} {{
    const SIZE: u64 = <Self as puya_sdk::Arc4Codec>::FIXED_LEN;
}}
{box_hook_defs}
/// Field-level in-place accessors for `{name_str}` stored in a box.
///
/// Generated `field_*` methods return composable [`puya_sdk::BoxView`] handles that
/// mutate fields directly with `box_extract`/`box_replace` (and resize hooks for dynamic
/// fields) instead of loading the whole box value. Use whole-box `get`/`set` or
/// `BoxMap::modify` only for small values or bulk value transforms; field-level access is
/// required when the enclosing box can exceed AVM's 4 KB stack limit.
#[allow(dead_code)]
{vis_str} trait {name_str}BoxExt<K: puya_sdk::StorageKey, H: puya_sdk::BoxResizeHook> {{
{box_ext_sigs}}}

impl<K: puya_sdk::StorageKey, H: puya_sdk::BoxResizeHook> {name_str}BoxExt<K, H> for puya_sdk::BoxView<{name_str}, K, H> {{
{box_ext_view_impls}}}

impl<K: puya_sdk::StorageKey> {name_str}BoxExt<K, puya_sdk::RootHook> for puya_sdk::StateBox<{name_str}, K> {{
{box_ext_statebox_impls}}}

impl<K: puya_sdk::StorageKey> {name_str}BoxExt<K, puya_sdk::RootHook> for puya_sdk::Box<{name_str}, K> {{
{box_ext_statebox_impls}}}
"#
    );

    let impl_ts: TokenStream = impls.parse().expect("valid arc4_struct impls");
    out.extend(impl_ts);
    out
}

/// Expands `#[puya_macros::event]` / `#[puya_macros::event(name = "...", abi = "...")]`:
/// applies full `#[arc4_struct]` codec expansion, implements `puya_sdk::arc4::Arc28Event`
/// (with the 4-byte ARC-28 selector inferred from `rustc` types unless overridden via `abi`),
/// and attaches `#[doc(alias = "__puya_event:<EventName>:<abi_override>")]` for ARC-56 emission.
pub fn expand_event(attr: TokenStream, item: TokenStream) -> TokenStream {
    let attr_tokens: Vec<TokenTree> = attr.into_iter().collect();
    let mut event_name_override: Option<String> = None;
    let mut abi_override: Option<String> = None;
    for (k, v) in parse_attr_items(&attr_tokens) {
        match (k.as_str(), v) {
            ("name", AttrVal::Str(s)) => event_name_override = Some(s),
            ("abi", AttrVal::Str(s)) => abi_override = Some(s),
            _ => {}
        }
    }

    let tokens: Vec<TokenTree> = item.clone().into_iter().collect();
    let Some(struct_pos) = tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "struct"))
    else {
        return compile_err("#[puya_macros::event] can only be applied to a `struct`");
    };
    let Some(TokenTree::Ident(struct_name)) = tokens.get(struct_pos + 1) else {
        return compile_err("#[puya_macros::event] expected a struct name");
    };
    let name_str = struct_name.to_string();
    let event_name = event_name_override.unwrap_or_else(|| name_str.clone());
    let escaped_name = event_name.replace('\\', "\\\\").replace('"', "\\\"");

    let (escaped_sig, selector_method) = if let Some(sig) = abi_override {
        let [s0, s1, s2, s3] = arc4_selector(&sig);
        let escaped = sig.replace('\\', "\\\\").replace('"', "\\\"");
        let method = format!(
            r#"
    #[inline(always)]
    fn event_selector() -> puya_sdk::Bytes {{
        puya_sdk::Bytes::from_slice(&[0x{s0:02x}, 0x{s1:02x}, 0x{s2:02x}, 0x{s3:02x}])
    }}
"#
        );
        (escaped, method)
    } else {
        (String::new(), String::new())
    };

    let mut out: TokenStream = format!(
        "#[doc(alias = \"__puya_event:{escaped_name}:{escaped_sig}\")]\n"
    )
    .parse()
    .expect("valid event alias");
    out.extend(expand_arc4_struct(item));
    let event_impl: TokenStream = format!(
        r#"
impl puya_sdk::arc4::Arc28Event for {name_str} {{
    const EVENT_NAME: &'static str = "{escaped_name}";{selector_method}
}}
"#
    )
    .parse()
    .expect("valid Arc28Event impl");
    out.extend(event_impl);
    out
}

/// Expands `#[puya_macros::contract]` on either a `struct` definition or an `impl` block.
pub fn expand_contract(attr: TokenStream, item: TokenStream) -> TokenStream {
    let attr_tokens: Vec<TokenTree> = attr.into_iter().collect();
    let tokens: Vec<TokenTree> = item.into_iter().collect();

    // Skip leading attributes/visibility to distinguish `struct`, `impl`, and `trait`.
    let mut i = 0;
    while i < tokens.len() {
        if let Some((_, _, next)) = parse_outer_attr(&tokens, i) {
            i = next;
            continue;
        }
        if matches!(&tokens[i], TokenTree::Ident(id) if matches!(id.to_string().as_str(), "pub" | "unsafe" | "auto")) {
            i += 1;
            if i < tokens.len() && matches!(&tokens[i], TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis) {
                i += 1;
            }
            continue;
        }
        break;
    }

    match tokens.get(i) {
        Some(TokenTree::Ident(id)) if id.to_string() == "struct" => {
            expand_contract_struct(&attr_tokens, &tokens, i)
        }
        Some(TokenTree::Ident(id)) if id.to_string() == "impl" => {
            expand_contract_impl(&attr_tokens, &tokens, i)
        }
        Some(TokenTree::Ident(id)) if id.to_string() == "trait" => {
            if !attr_tokens.is_empty() {
                return compile_err(
                    "`#[puya_sdk::contract]` on a trait does not accept arguments; put shell options such as `name` on the concrete contract struct or `#[contract] impl` block",
                );
            }
            expand_contract_trait(&tokens, i)
        }
        _ => compile_err(
            "#[puya_macros::contract] must be applied to a `struct`, `impl` block, or `trait`",
        ),
    }
}

#[derive(Clone, Debug)]
struct StorageFieldSpec {
    /// Source spelling used in struct literals (may be a raw identifier such as `r#type`).
    rust_field_name: String,
    /// Canonical field name for ARC-56 metadata and generated ZST key identifiers.
    field_name: String,
    kind: &'static str, // "global" | "local" | "box_map" | "box_vec" | "other"
    ctor_expr: String,
    key: String,
    name: Option<String>,
    key_type: Option<String>,
    value_type: Option<String>,
}

/// Parsed `#[state(...)]` options shared by struct fields and state-trait methods.
#[derive(Clone, Debug, Default)]
struct StateAttrOptions {
    key: Option<String>,
    name: Option<String>,
    key_type: Option<String>,
    value_type: Option<String>,
}

/// Parses `#[state(...)]` key/name/key_type/value_type options.
///
/// `strict` is used for `#[contract]` trait getters: unknown options or options missing a
/// string value are rejected. Direct contract struct fields keep the lenient behavior (ignoring
/// unknown/malformed options so existing fixtures with extra metadata keys still compile).
fn parse_state_attr_options(
    args: &[TokenTree],
    ctx: &str,
    strict: bool,
) -> Result<StateAttrOptions, TokenStream> {
    let mut opts = StateAttrOptions::default();
    for (k, v) in parse_attr_kv(args) {
        match k.as_str() {
            "key" | "prefix" | "key_prefix" => match v {
                Some(val) => opts.key = Some(val),
                None if strict => {
                    return Err(compile_err(&format!(
                        "`#[state]` option `{k}` on {ctx} requires a string value"
                    )));
                }
                None => {}
            },
            "name" => match v {
                Some(val) => opts.name = Some(val),
                None if strict => {
                    return Err(compile_err(&format!(
                        "`#[state]` option `name` on {ctx} requires a string value"
                    )));
                }
                None => {}
            },
            "key_type" => match v {
                Some(val) => opts.key_type = Some(val),
                None if strict => {
                    return Err(compile_err(&format!(
                        "`#[state]` option `key_type` on {ctx} requires a string value"
                    )));
                }
                None => {}
            },
            "value_type" => match v {
                Some(val) => opts.value_type = Some(val),
                None if strict => {
                    return Err(compile_err(&format!(
                        "`#[state]` option `value_type` on {ctx} requires a string value"
                    )));
                }
                None => {}
            },
            other if strict => {
                return Err(compile_err(&format!(
                    "unknown option `{other}` in #[state] on {ctx} (expected key, prefix, key_prefix, name, key_type, or value_type)"
                )));
            }
            _ => {}
        }
    }
    Ok(opts)
}

fn storage_type_head(ty_tokens: &[TokenTree]) -> Option<String> {
    // Find the last ident before `<` (e.g. `puya_sdk::GlobalState<u64>` -> `GlobalState`).
    let mut last_ident = None;
    for tt in ty_tokens {
        match tt {
            TokenTree::Ident(id) => last_ident = Some(id.to_string()),
            TokenTree::Punct(p) if p.as_char() == '<' => break,
            _ => {}
        }
    }
    last_ident
}

fn classify_storage_type(ty_tokens: &[TokenTree]) -> Option<&'static str> {
    match storage_type_head(ty_tokens).as_deref() {
        Some("GlobalState") => Some("global"),
        Some("GlobalMap") => Some("global_map"),
        Some("LocalState") => Some("local"),
        Some("LocalMap") => Some("local_map"),
        Some("StateBox") | Some("AvmBox") | Some("Box") => Some("box"),
        Some("BoxRef") => Some("box_ref"),
        Some("BoxMap") => Some("box_map"),
        Some("BoxVec") => Some("box_vec"),
        _ => None,
    }
}

/// Rewrites a storage field type like `GlobalState<T>` or `BoxMap<K, V>` to append
/// a ZST key marker type parameter (`GlobalState<T, __PuyaKey_...>` / `BoxMap<K, V, __PuyaKey_...>`),
/// returning `None` if the field already specifies a custom key type argument.
fn inject_zst_key_param(
    ty_tokens: &[TokenTree],
    expected_args: usize,
    key_ident: &str,
) -> Option<Vec<TokenTree>> {
    let open_idx = ty_tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Punct(p) if p.as_char() == '<'))?;
    let mut depth: usize = 0;
    let mut close_idx = None;
    for (idx, tt) in ty_tokens.iter().enumerate().skip(open_idx) {
        match tt {
            TokenTree::Punct(p) if p.as_char() == '<' => depth += 1,
            TokenTree::Punct(p) if p.as_char() == '>' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close_idx = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let close_idx = close_idx?;
    if close_idx + 1 != ty_tokens.len() {
        return None;
    }
    let inner = &ty_tokens[open_idx + 1..close_idx];
    let arg_count = split_top_level_commas(inner).len();
    if arg_count != expected_args {
        return None;
    }

    let mut out = ty_tokens[..close_idx].to_vec();
    if let Some(TokenTree::Punct(p)) = out.last_mut()
        && p.spacing() == Spacing::Joint
    {
        *p = Punct::new(p.as_char(), Spacing::Alone);
    }
    let has_trailing_comma = matches!(out.last(), Some(TokenTree::Punct(p)) if p.as_char() == ',');
    if !has_trailing_comma {
        out.push(TokenTree::Punct(Punct::new(',', Spacing::Alone)));
    }
    let key_ts: TokenStream = key_ident.parse().ok()?;
    out.extend(key_ts);
    out.push(TokenTree::Punct(Punct::new('>', Spacing::Alone)));
    Some(out)
}

fn escape_attr_string(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn escape_storage_key_metadata(key: &str) -> String {
    escape_attr_string(key).replace(':', "\\\\:")
}

fn zst_key_def(zst_key_ident: &str, escaped_key: &str) -> String {
    format!(
        r#"
#[doc(hidden)]
#[allow(non_camel_case_types)]
#[derive(Copy, Clone)]
pub struct {zst_key_ident};

impl puya_sdk::StorageKey for {zst_key_ident} {{
    #[inline(always)]
    fn key_bytes(self) -> puya_sdk::Bytes {{
        puya_sdk::Bytes::from_slice(b"{escaped_key}")
    }}
}}
"#
    )
}

fn storage_metadata_aliases(
    field_name: &str,
    kind: &str,
    key: &str,
    name: Option<&str>,
    key_type: Option<&str>,
    value_type: Option<&str>,
) -> String {
    let mut attrs = String::new();
    let safe_key = escape_storage_key_metadata(key);
    attrs.push_str(&format!(
        "#[doc(alias = \"__puya_storage:{kind}:{field_name}:{safe_key}\")]\n"
    ));
    if let Some(n) = name {
        let safe_name = escape_storage_key_metadata(n);
        attrs.push_str(&format!(
            "#[doc(alias = \"__puya_storage_name:{field_name}:{safe_name}\")]\n"
        ));
    }
    if let Some(kt) = key_type {
        let safe = escape_attr_string(kt);
        attrs.push_str(&format!(
            "#[doc(alias = \"__puya_storage_key_type:{field_name}:{safe}\")]\n"
        ));
    }
    if let Some(vt) = value_type {
        let safe = escape_attr_string(vt);
        attrs.push_str(&format!(
            "#[doc(alias = \"__puya_storage_value_type:{field_name}:{safe}\")]\n"
        ));
    }
    attrs
}

/// Rewrites a supported storage-handle type to append the generated ZST key marker (or falls
/// back to a runtime key constructor when the user already supplied a custom key type) and
/// returns `(getter_constructor_expr, rewritten_type_tokens)`.
fn rewrite_storage_handle_type(
    kind: Option<&str>,
    ty_tokens: &[TokenTree],
    zst_key_ident: &str,
    escaped_key: &str,
) -> (String, Option<Vec<TokenTree>>) {
    match kind {
        Some("global") => {
            if let Some(rewritten) = inject_zst_key_param(ty_tokens, 1, zst_key_ident) {
                (
                    format!("puya_sdk::GlobalState::from_key({zst_key_ident})"),
                    Some(rewritten),
                )
            } else {
                (
                    format!("puya_sdk::GlobalState::new(b\"{escaped_key}\")"),
                    None,
                )
            }
        }
        Some("global_map") => {
            if let Some(rewritten) = inject_zst_key_param(ty_tokens, 2, zst_key_ident) {
                (
                    format!("puya_sdk::GlobalMap::from_key({zst_key_ident})"),
                    Some(rewritten),
                )
            } else {
                (
                    format!("puya_sdk::GlobalMap::new(b\"{escaped_key}\")"),
                    None,
                )
            }
        }
        Some("local") => {
            if let Some(rewritten) = inject_zst_key_param(ty_tokens, 1, zst_key_ident) {
                (
                    format!("puya_sdk::LocalState::from_key({zst_key_ident})"),
                    Some(rewritten),
                )
            } else {
                (
                    format!("puya_sdk::LocalState::new(b\"{escaped_key}\")"),
                    None,
                )
            }
        }
        Some("local_map") => {
            if let Some(rewritten) = inject_zst_key_param(ty_tokens, 2, zst_key_ident) {
                (
                    format!("puya_sdk::LocalMap::from_key({zst_key_ident})"),
                    Some(rewritten),
                )
            } else {
                (
                    format!("puya_sdk::LocalMap::new(b\"{escaped_key}\")"),
                    None,
                )
            }
        }
        Some("box") => {
            let box_ctor = if storage_type_head(ty_tokens).as_deref() == Some("Box") {
                "puya_sdk::Box"
            } else {
                "puya_sdk::StateBox"
            };
            if let Some(rewritten) = inject_zst_key_param(ty_tokens, 1, zst_key_ident) {
                (
                    format!("{box_ctor}::from_key({zst_key_ident})"),
                    Some(rewritten),
                )
            } else {
                (format!("{box_ctor}::new(b\"{escaped_key}\")"), None)
            }
        }
        Some("box_ref") => {
            let has_angle = ty_tokens
                .iter()
                .any(|tt| matches!(tt, TokenTree::Punct(p) if p.as_char() == '<'));
            if !has_angle {
                let mut out = ty_tokens.to_vec();
                out.push(TokenTree::Punct(Punct::new('<', Spacing::Alone)));
                let key_ts: TokenStream = zst_key_ident.parse().expect("valid key ident");
                out.extend(key_ts);
                out.push(TokenTree::Punct(Punct::new('>', Spacing::Alone)));
                (
                    format!("puya_sdk::BoxRef::from_key({zst_key_ident})"),
                    Some(out),
                )
            } else {
                (format!("puya_sdk::BoxRef::new(b\"{escaped_key}\")"), None)
            }
        }
        Some("box_map") => {
            if let Some(rewritten) = inject_zst_key_param(ty_tokens, 2, zst_key_ident) {
                (
                    format!("puya_sdk::BoxMap::from_key({zst_key_ident})"),
                    Some(rewritten),
                )
            } else {
                (format!("puya_sdk::BoxMap::new(b\"{escaped_key}\")"), None)
            }
        }
        Some("box_vec") => {
            if let Some(rewritten) = inject_zst_key_param(ty_tokens, 1, zst_key_ident) {
                (
                    format!("puya_sdk::BoxVec::from_key({zst_key_ident})"),
                    Some(rewritten),
                )
            } else {
                (format!("puya_sdk::BoxVec::new(b\"{escaped_key}\")"), None)
            }
        }
        _ => ("core::default::Default::default()".to_string(), None),
    }
}

fn build_contract_meta_attrs(
    attr_tokens: &[TokenTree],
    rust_struct_name: &str,
) -> Result<(String, String), TokenStream> {
    let mut display_name = rust_struct_name.to_string();
    let mut avm_version: Option<u32> = None;
    let mut autosalt: Option<bool> = None;
    let mut gu: Option<String> = None;
    let mut gb: Option<String> = None;
    let mut lu: Option<String> = None;
    let mut lb: Option<String> = None;
    let mut scratch_slots: Option<String> = None;
    let mut key_type: Option<String> = None;
    let mut contract_events: Vec<String> = Vec::new();

    for (k, v) in parse_attr_items(attr_tokens) {
        match (k.as_str(), v) {
            ("name", AttrVal::Str(s)) => display_name = s,
            ("avm_version", AttrVal::Str(s)) => match s.parse::<u32>() {
                Ok(ver) if (10..=13).contains(&ver) => avm_version = Some(ver),
                _ => {
                    return Err(compile_err(&format!(
                        "invalid avm_version `{s}` in #[contract] (expected 10..=13)"
                    )));
                }
            },
            ("autosalt", AttrVal::Str(s)) => match s.as_str() {
                "true" => autosalt = Some(true),
                "false" => autosalt = Some(false),
                _ => {
                    return Err(compile_err(&format!(
                        "invalid autosalt `{s}` in #[contract] (expected true or false)"
                    )));
                }
            },
            ("autosalt", AttrVal::Flag) => autosalt = Some(true),
            ("global_uints", AttrVal::Str(s)) => gu = Some(s),
            ("global_bytes", AttrVal::Str(s)) => gb = Some(s),
            ("local_uints", AttrVal::Str(s)) => lu = Some(s),
            ("local_bytes", AttrVal::Str(s)) => lb = Some(s),
            ("state_totals", AttrVal::Nested(kvs)) => {
                for (sk, sv) in kvs {
                    if let Some(val) = sv {
                        match sk.as_str() {
                            "global_uints" => gu = Some(val),
                            "global_bytes" => gb = Some(val),
                            "local_uints" => lu = Some(val),
                            "local_bytes" => lb = Some(val),
                            other => {
                                return Err(compile_err(&format!(
                                    "unknown state_totals option `{other}` in #[contract]"
                                )));
                            }
                        }
                    }
                }
            }
            ("scratch_slots", AttrVal::Str(s)) => {
                if let Err(msg) = validate_scratch_slots_spec(&s) {
                    return Err(compile_err(&msg));
                }
                scratch_slots = Some(s);
            }
            ("key_type", AttrVal::Str(s)) => key_type = Some(s),
            ("events", AttrVal::List(list)) => {
                contract_events.extend(list);
            }
            (other, _) => {
                return Err(compile_err(&format!(
                    "unknown option `{other}` in #[contract]"
                )));
            }
        }
    }

    let mut attrs = format!("#[doc(alias = \"__puya_contract:{display_name}\")]\n");
    if let Some(ver) = avm_version {
        attrs.push_str(&format!("#[doc(alias = \"__puya_avm_version:{ver}\")]\n"));
    }
    if let Some(salt) = autosalt {
        attrs.push_str(&format!("#[doc(alias = \"__puya_autosalt:{salt}\")]\n"));
    }
    if gu.is_some() || gb.is_some() || lu.is_some() || lb.is_some() {
        attrs.push_str(&format!(
            "#[doc(alias = \"__puya_state_totals:{}:{}:{}:{}\")]\n",
            gu.as_deref().unwrap_or(""),
            gb.as_deref().unwrap_or(""),
            lu.as_deref().unwrap_or(""),
            lb.as_deref().unwrap_or(""),
        ));
    }
    if let Some(ss) = scratch_slots {
        attrs.push_str(&format!("#[doc(alias = \"__puya_scratch_slots:{ss}\")]\n"));
    }
    if let Some(kt) = key_type {
        let kt = kt.replace('\\', "\\\\").replace('"', "\\\"");
        attrs.push_str(&format!(
            "#[doc(alias = \"__puya_contract_key_type:{kt}\")]\n"
        ));
    }
    for ev in &contract_events {
        let safe_ev = ev.replace('"', "\\\"");
        attrs.push_str(&format!(
            "#[doc(alias = \"__puya_contract_event:{safe_ev}\")]\n"
        ));
    }
    Ok((display_name, attrs))
}

fn expand_contract_struct(
    attr_tokens: &[TokenTree],
    tokens: &[TokenTree],
    struct_pos: usize,
) -> TokenStream {
    let Some(TokenTree::Ident(struct_name)) = tokens.get(struct_pos + 1) else {
        return compile_err("#[puya_macros::contract] expected a struct name");
    };
    let name_str = struct_name.to_string();

    let (_display_name, meta_attrs) = match build_contract_meta_attrs(attr_tokens, &name_str) {
        Ok(v) => v,
        Err(e) => return e,
    };
    expand_state_struct(
        tokens,
        struct_pos,
        &name_str,
        meta_attrs,
        "#[puya_macros::contract]",
    )
}

struct ParsedMethod {
    spec: AbiMethodSpec,
    aliases: String,
}

#[allow(clippy::too_many_arguments)]
fn parse_method_attrs(
    items: Vec<(String, AttrVal)>,
    owner_name: &str,
    rust_name: &str,
    params: Vec<MethodParam>,
    ret_ty_str: String,
    ret_is_unit: bool,
    ret_is_never: bool,
) -> Result<ParsedMethod, TokenStream> {
    let mut readonly = false;
    let mut create_mode = CreateMode::Disallow;
    let mut abi_name = rust_name.to_string();
    let mut abi_override: Option<String> = None;
    let mut on_completions: Vec<String> = Vec::new();
    let mut validate_encoding = true;
    let mut resource_index = false;
    let mut default_args: Vec<(String, String, String)> = Vec::new();
    let mut method_events: Vec<String> = Vec::new();

    for (k, v) in items {
        match (k.as_str(), v) {
            ("readonly", AttrVal::Flag) => readonly = true,
            ("readonly", AttrVal::Str(s)) => readonly = s != "false",
            ("create", AttrVal::Flag) => create_mode = CreateMode::Require,
            ("create", AttrVal::Str(s)) => match s.as_str() {
                "require" | "true" => create_mode = CreateMode::Require,
                "allow" => create_mode = CreateMode::Allow,
                "disallow" | "false" => create_mode = CreateMode::Disallow,
                other => {
                    return Err(compile_err(&format!(
                        "unknown create mode `{other}` in #[method] (expected \"allow\", \"require\", or \"disallow\")"
                    )));
                }
            },
            ("name", AttrVal::Str(val)) => abi_name = val,
            ("abi", AttrVal::Str(val)) => abi_override = Some(val),
            ("validate_encoding", AttrVal::Str(val)) => {
                validate_encoding = val != "unsafe_disabled";
            }
            ("resource_encoding", AttrVal::Str(val)) => match val.as_str() {
                "index" => resource_index = true,
                "value" => resource_index = false,
                other => {
                    return Err(compile_err(&format!(
                        "unknown resource_encoding `{other}` in #[method] (expected \"index\" or \"value\")"
                    )));
                }
            },
            ("allow_actions", AttrVal::List(list)) => {
                for item in list {
                    let trimmed = item.trim();
                    if let Some(canon) = canonical_oc_name(trimmed) {
                        on_completions.push(canon.to_string());
                    } else {
                        return Err(compile_err(&format!(
                            "unknown allow_actions entry `{trimmed}` in #[method]"
                        )));
                    }
                }
            }
            ("allow_actions", AttrVal::Str(val)) | ("on_completion", AttrVal::Str(val)) => {
                for oc in val.split(',') {
                    let trimmed = oc.trim();
                    if let Some(canon) = canonical_oc_name(trimmed) {
                        on_completions.push(canon.to_string());
                    } else {
                        return Err(compile_err(&format!(
                            "unknown on_completion `{trimmed}` in #[method]"
                        )));
                    }
                }
            }
            ("default_args", AttrVal::Nested(kvs)) => {
                for (arg_name, spec_opt) in kvs {
                    if let Some(spec) = spec_opt {
                        let (src, data) = if let Some((s, d)) = spec.split_once(':') {
                            (s.to_string(), d.to_string())
                        } else {
                            ("global".to_string(), spec)
                        };
                        default_args.push((arg_name, src, data));
                    }
                }
            }
            ("events", AttrVal::List(list)) => {
                method_events.extend(list);
            }
            (other, AttrVal::Flag) => {
                if let Some(canon) = canonical_oc_name(other) {
                    on_completions.push(canon.to_string());
                } else {
                    return Err(compile_err(&format!(
                        "unknown option `{other}` in #[method]"
                    )));
                }
            }
            (other, _) => {
                return Err(compile_err(&format!(
                    "unknown option `{other}` in #[method]"
                )));
            }
        }
    }
    if on_completions.is_empty() {
        on_completions.push("NoOp".to_string());
    }
    let explicit_selector = abi_override.as_ref().map(|sig| {
        let sel = arc4_selector(sig);
        (sig.clone(), sel)
    });
    let oc_list = on_completions.join(",");
    let create_str = create_mode.as_str();
    let res_str = if resource_index { "index" } else { "value" };
    let escaped_owner = owner_name.replace('\\', "\\\\").replace('"', "\\\"");
    let mut aliases = format!(
        "#[allow(unused_variables)]\n#[doc(alias = \"__puya_abi_method:{escaped_owner}:{abi_name}:{readonly}:{create_str}:{oc_list}:{res_str}\")]\n"
    );
    if let Some(sig) = &abi_override {
        let escaped_sig = sig.replace('\\', "\\\\").replace('"', "\\\"");
        aliases.push_str(&format!(
            "#[doc(alias = \"__puya_abi_override:{escaped_sig}\")]\n"
        ));
    }
    for (arg_name, src, data) in &default_args {
        let safe_data = data.replace(':', "\\:").replace('"', "\\\"");
        aliases.push_str(&format!(
            "#[doc(alias = \"__puya_default_arg:{arg_name}:{src}:{safe_data}\")]\n"
        ));
    }
    for ev in &method_events {
        let safe_ev = ev.replace('"', "\\\"");
        aliases.push_str(&format!(
            "#[doc(alias = \"__puya_method_event:{safe_ev}\")]\n"
        ));
    }
    let spec = AbiMethodSpec {
        rust_name: rust_name.to_string(),
        create_mode,
        on_completions,
        params,
        ret_ty_str,
        ret_is_unit,
        ret_is_never,
        explicit_selector,
        validate_encoding,
    };
    Ok(ParsedMethod { spec, aliases })
}

/// Finds the `fn` keyword of a trait item, accepting leading qualifiers such as `async`,
/// `unsafe`, `const`, `extern`, `default`, and visibility tokens. Returns `None` for non-function
/// items.
fn find_trait_fn_keyword(item_tokens: &[TokenTree]) -> Option<usize> {
    let mut i = 0;
    while i < item_tokens.len() {
        match &item_tokens[i] {
            TokenTree::Ident(id) if id.to_string() == "fn" => return Some(i),
            TokenTree::Ident(id)
                if matches!(
                    id.to_string().as_str(),
                    "pub" | "unsafe" | "async" | "const" | "extern" | "default"
                ) =>
            {
                let is_pub = id.to_string() == "pub";
                i += 1;
                if is_pub
                    && matches!(
                        item_tokens.get(i),
                        Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis
                    )
                {
                    i += 1;
                }
                if matches!(item_tokens.get(i), Some(TokenTree::Literal(_))) {
                    // `extern "C" fn ...`
                    i += 1;
                }
            }
            _ => return None,
        }
    }
    None
}

#[derive(Default)]
struct TraitHeaderInfo {
    has_generics: bool,
    has_supertraits: bool,
    has_where_clause: bool,
}

fn analyze_trait_header(header: &[TokenTree]) -> TraitHeaderInfo {
    let mut info = TraitHeaderInfo::default();
    let mut angle_depth: usize = 0;
    let mut in_where = false;
    for tt in header {
        match tt {
            TokenTree::Ident(id) if id.to_string() == "where" && angle_depth == 0 => {
                in_where = true;
                info.has_where_clause = true;
            }
            TokenTree::Punct(p) if p.as_char() == '<' => {
                if angle_depth == 0 && !in_where && !info.has_supertraits {
                    info.has_generics = true;
                }
                angle_depth += 1;
            }
            TokenTree::Punct(p) if p.as_char() == '>' => {
                angle_depth = angle_depth.saturating_sub(1);
            }
            TokenTree::Punct(p) if p.as_char() == ':' && angle_depth == 0 && !in_where => {
                info.has_supertraits = true;
            }
            _ => {}
        }
    }
    info
}

fn trait_vis_prefix(tokens_before_trait: &[TokenTree]) -> String {
    let mut vis_tokens: Vec<TokenTree> = Vec::new();
    for (idx, tt) in tokens_before_trait.iter().enumerate() {
        if let TokenTree::Ident(id) = tt
            && id.to_string() == "pub"
        {
            vis_tokens.push(tt.clone());
            if let Some(TokenTree::Group(g)) = tokens_before_trait.get(idx + 1)
                && g.delimiter() == Delimiter::Parenthesis
            {
                vis_tokens.push(tokens_before_trait[idx + 1].clone());
            }
        }
    }
    if vis_tokens.is_empty() {
        String::new()
    } else {
        format!("{} ", tokens_to_string(&vis_tokens))
    }
}

fn trait_has_object_safe_receiver(param_group: &Group) -> bool {
    let param_toks: Vec<TokenTree> = param_group.stream().into_iter().collect();
    let Some(first) = split_top_level_commas(&param_toks).into_iter().next() else {
        return false;
    };
    let compact: String = tokens_to_string(&first)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    matches!(compact.as_str(), "&self" | "&mutself")
}

/// Returns true when a trait item is a bodyless method declaration whose return type is a
/// supported storage handle (e.g. `fn version(&self) -> GlobalState<String>;`).
fn trait_item_looks_like_state_getter(item_tokens: &[TokenTree]) -> bool {
    let Some(fn_idx) = find_trait_fn_keyword(item_tokens) else {
        return false;
    };
    if !matches!(item_tokens.last(), Some(TokenTree::Punct(p)) if p.as_char() == ';') {
        return false;
    }
    let Some(params_idx) = item_tokens
        .get(fn_idx + 2)
        .and_then(|tt| match tt {
            TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis => Some(fn_idx + 2),
            _ => None,
        })
    else {
        return false;
    };
    let after_params = &item_tokens[params_idx + 1..item_tokens.len() - 1];
    let Some(arrow_idx) = after_params.windows(2).position(|w| {
        matches!(&w[0], TokenTree::Punct(p) if p.as_char() == '-')
            && matches!(&w[1], TokenTree::Punct(p) if p.as_char() == '>')
    }) else {
        return false;
    };
    let ret_tokens = &after_params[arrow_idx + 2..];
    classify_storage_type(ret_tokens).is_some()
}

/// Expands `#[puya_sdk::contract]` on a trait declaration.
///
/// A contract trait may contain storage getters (inferred from bodyless methods returning a
/// supported storage handle; `#[state(...)]` supplies key/name/type overrides), ABI methods
/// (`#[method]`, with or without default bodies), and non-ABI helper defaults. It emits the `__puya_contract_trait`
/// marker alias, ZST storage key markers + metadata aliases, a hidden
/// `__puya_contract_trait_dispatch` default method for traits with ABI methods, and a companion
/// typed call client module (`__puya_client_<Trait>`) for non-generic method-bearing traits.
fn expand_contract_trait(tokens: &[TokenTree], trait_pos: usize) -> TokenStream {
    let Some(TokenTree::Ident(trait_name_ident)) = tokens.get(trait_pos + 1) else {
        return compile_err("#[puya_sdk::contract] expected a trait name");
    };
    let trait_name = trait_name_ident.to_string();
    for tt in &tokens[..trait_pos] {
        if let TokenTree::Ident(id) = tt {
            let keyword = id.to_string();
            if matches!(keyword.as_str(), "unsafe" | "auto") {
                return compile_err(&format!(
                    "`{keyword}` contract trait `{trait_name}` is not supported by #[puya_sdk::contract]"
                ));
            }
        }
    }
    let Some(body_rel) = tokens[trait_pos + 2..]
        .iter()
        .position(|tt| matches!(tt, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace))
    else {
        return compile_err("#[puya_sdk::contract] expected a trait body `{ ... }`");
    };
    let body_pos = trait_pos + 2 + body_rel;
    let TokenTree::Group(body_group) = &tokens[body_pos] else {
        unreachable!()
    };
    let body_tokens: Vec<TokenTree> = body_group.stream().into_iter().collect();
    let header_info = analyze_trait_header(&tokens[trait_pos + 2..body_pos]);

    let mut transformed_body = TokenStream::new();
    let mut marker_defs = String::new();
    let mut trait_attrs = String::from("#[doc(alias = \"__puya_contract_trait\")]\n");
    let mut specs: Vec<AbiMethodSpec> = Vec::new();
    let mut dyn_blocking_item: Option<String> = None;

    let mut i = 0;
    while i < body_tokens.len() {
        let mut state_attrs: Vec<Vec<TokenTree>> = Vec::new();
        let mut method_attr: Option<Vec<(String, AttrVal)>> = None;
        let mut kept_attrs: Vec<TokenTree> = Vec::new();
        while i < body_tokens.len() {
            if let Some((attr_name, args, next)) = parse_outer_attr(&body_tokens, i) {
                match attr_name.as_str() {
                    "state" => {
                        state_attrs.push(args.unwrap_or_default());
                        i = next;
                        continue;
                    }
                    "method" => {
                        method_attr =
                            Some(args.map(|a| parse_attr_items(&a)).unwrap_or_default());
                        i = next;
                        continue;
                    }
                    "bare" => {
                        return compile_err(&format!(
                            "`#[bare]` is not allowed in contract trait `{trait_name}`; place bare application-call handlers on the concrete `#[puya_sdk::contract] impl` block"
                        ));
                    }
                    "init" => {
                        return compile_err(&format!(
                            "`#[init]` is not allowed in contract trait `{trait_name}`; place the initialization handler on the concrete `#[puya_sdk::contract] impl` block"
                        ));
                    }
                    _ => {
                        kept_attrs.extend_from_slice(&body_tokens[i..next]);
                        i = next;
                        continue;
                    }
                }
            }
            break;
        }
        if i >= body_tokens.len() {
            if !state_attrs.is_empty() || method_attr.is_some() || !kept_attrs.is_empty() {
                return compile_err(&format!(
                    "#[puya_sdk::contract] could not parse trait `{trait_name}` item (unexpected end after attributes)"
                ));
            }
            break;
        }
        if !state_attrs.is_empty() && method_attr.is_some() {
            return compile_err(&format!(
                "`#[state]` and `#[method]` cannot be applied to the same item in contract trait `{trait_name}`"
            ));
        }

        let sig_start = i;
        let mut item_end = i;
        let mut terminated = false;
        while item_end < body_tokens.len() {
            match &body_tokens[item_end] {
                TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
                    item_end += 1;
                    terminated = true;
                    break;
                }
                TokenTree::Punct(p) if p.as_char() == ';' => {
                    item_end += 1;
                    terminated = true;
                    break;
                }
                _ => item_end += 1,
            }
        }
        if !terminated {
            return compile_err(&format!(
                "#[puya_sdk::contract] could not parse trait `{trait_name}` item (missing `;` or body)"
            ));
        }
        let item_tokens = &body_tokens[sig_start..item_end];

        // Bodyless trait methods returning a supported storage handle are inferred as state
        // getters even without an explicit `#[state]` attribute; `#[state(...)]` is only needed
        // to override the default key/prefix or ARC-56 display name.
        let implicit_state = state_attrs.is_empty()
            && method_attr.is_none()
            && trait_item_looks_like_state_getter(item_tokens);
        if !state_attrs.is_empty() || implicit_state {
            let Some(fn_idx) = find_trait_fn_keyword(item_tokens) else {
                return compile_err(&format!(
                    "`#[state]` can only be applied to trait methods (`fn` items) in `{trait_name}`"
                ));
            };
            let Some(TokenTree::Ident(fn_name_ident)) = item_tokens.get(fn_idx + 1) else {
                return compile_err(&format!(
                    "#[puya_sdk::contract] expected a method name after `fn` in trait `{trait_name}`"
                ));
            };
            let rust_method_name = fn_name_ident.to_string();
            let field_name = strip_raw_ident(&rust_method_name).to_string();
            let method_label = format!("{trait_name}::{field_name}");

            for tt in &item_tokens[..fn_idx] {
                if let TokenTree::Ident(id) = tt {
                    let qualifier = id.to_string();
                    if matches!(
                        qualifier.as_str(),
                        "async" | "unsafe" | "const" | "extern" | "default"
                    ) {
                        return compile_err(&format!(
                            "`#[state]` method `{method_label}` cannot use the `{qualifier}` qualifier"
                        ));
                    }
                }
            }
            if matches!(item_tokens.get(fn_idx + 2), Some(TokenTree::Punct(p)) if p.as_char() == '<')
            {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` cannot have generic parameters or a `where` clause"
                ));
            }
            let params_idx = fn_idx + 2;
            let Some(TokenTree::Group(params_group)) = item_tokens.get(params_idx) else {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` expected a parameter list `(&self)`"
                ));
            };
            if params_group.delimiter() != Delimiter::Parenthesis {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` expected a parameter list `(&self)`"
                ));
            }
            let param_tokens: Vec<TokenTree> = params_group.stream().into_iter().collect();
            let param_chunks = split_top_level_commas(&param_tokens);
            let valid_receiver = param_chunks.len() == 1 && {
                let compact: String = tokens_to_string(&param_chunks[0])
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                compact == "&self"
            };
            if !valid_receiver {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` must take exactly one `&self` receiver and no other parameters"
                ));
            }

            let last_is_body = matches!(
                item_tokens.last(),
                Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace
            );
            let last_is_semi = matches!(
                item_tokens.last(),
                Some(TokenTree::Punct(p)) if p.as_char() == ';'
            );
            if last_is_body {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` must be a declaration without a body (ending in `;`)"
                ));
            }
            if !last_is_semi {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` must end with `;` (no body)"
                ));
            }

            let semi_idx = item_tokens.len() - 1;
            let after_params = &item_tokens[params_idx + 1..semi_idx];
            if after_params
                .iter()
                .any(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "where"))
            {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` cannot have generic parameters or a `where` clause"
                ));
            }
            let is_arrow = matches!(after_params.first(), Some(TokenTree::Punct(p)) if p.as_char() == '-')
                && matches!(after_params.get(1), Some(TokenTree::Punct(p)) if p.as_char() == '>');
            if !is_arrow {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` is missing a return type; expected `-> <storage handle>` with a supported storage handle (`GlobalState`, `GlobalMap`, `LocalState`, `LocalMap`, `Box`, `StateBox`, `AvmBox`, `BoxRef`, `BoxMap`, or `BoxVec`)"
                ));
            }
            let ret_tokens = &after_params[2..];
            if ret_tokens.is_empty() {
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` is missing a return type; expected `-> <storage handle>` with a supported storage handle (`GlobalState`, `GlobalMap`, `LocalState`, `LocalMap`, `Box`, `StateBox`, `AvmBox`, `BoxRef`, `BoxMap`, or `BoxVec`)"
                ));
            }
            let Some(kind) = classify_storage_type(ret_tokens) else {
                let ret_display = tokens_to_string(ret_tokens);
                return compile_err(&format!(
                    "`#[state]` method `{method_label}` returns unsupported storage handle type `{ret_display}`; supported storage handles are `GlobalState`, `GlobalMap`, `LocalState`, `LocalMap`, `Box`, `StateBox`/`AvmBox`, `BoxRef`, `BoxMap`, and `BoxVec`"
                ));
            };

            let mut opts = StateAttrOptions::default();
            for args in &state_attrs {
                match parse_state_attr_options(args, &format!("method `{method_label}`"), true) {
                    Ok(parsed) => {
                        if let Some(val) = parsed.key {
                            opts.key = Some(val);
                        }
                        if let Some(val) = parsed.name {
                            opts.name = Some(val);
                        }
                        if let Some(val) = parsed.key_type {
                            opts.key_type = Some(val);
                        }
                        if let Some(val) = parsed.value_type {
                            opts.value_type = Some(val);
                        }
                    }
                    Err(e) => return e,
                }
            }
            let key = opts.key.unwrap_or_else(|| field_name.clone());
            let escaped_key = escape_attr_string(&key);
            let zst_key_ident = format!("__PuyaKey_{trait_name}_{field_name}");
            let (ctor_expr, rewritten_ty) =
                rewrite_storage_handle_type(Some(kind), ret_tokens, &zst_key_ident, &escaped_key);
            if rewritten_ty.is_some() {
                marker_defs.push_str(&zst_key_def(&zst_key_ident, &escaped_key));
            }
            trait_attrs.push_str(&storage_metadata_aliases(
                &field_name,
                kind,
                &key,
                opts.name.as_deref(),
                opts.key_type.as_deref(),
                opts.value_type.as_deref(),
            ));

            transformed_body.extend(kept_attrs);
            transformed_body.extend(
                "#[inline(always)]\n"
                    .parse::<TokenStream>()
                    .expect("valid inline attribute"),
            );
            transformed_body.extend(item_tokens[..=params_idx].iter().cloned());
            transformed_body.extend("->".parse::<TokenStream>().expect("valid return arrow"));
            if let Some(new_ty) = rewritten_ty {
                transformed_body.extend(new_ty);
            } else {
                transformed_body.extend(ret_tokens.iter().cloned());
            }
            let body_ts: TokenStream = format!("{{ {ctor_expr} }}")
                .parse()
                .expect("valid generated storage getter body");
            transformed_body.extend(body_ts);
            i = item_end;
            continue;
        }

        if let Some(items) = method_attr {
            let Some(fn_idx) = find_trait_fn_keyword(item_tokens) else {
                return compile_err(&format!(
                    "`#[method]` can only be applied to `fn` items in contract trait `{trait_name}`"
                ));
            };
            let Some(TokenTree::Ident(fn_name_ident)) = item_tokens.get(fn_idx + 1) else {
                return compile_err("expected function name after `fn`");
            };
            let rust_name = fn_name_ident.to_string();
            let method_label = format!("{trait_name}::{rust_name}");
            if let Err(e) = reject_method_qualifiers(&item_tokens[..fn_idx], &method_label) {
                return e;
            }
            let params_group = match method_params_group(item_tokens, fn_idx, &method_label) {
                Ok(g) => g,
                Err(e) => return e,
            };
            let has_body = matches!(
                item_tokens.last(),
                Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace
            );
            let after_params = &item_tokens[fn_idx + 3..item_tokens.len() - 1];
            let ret_ty_str = match parse_method_return_type(after_params, &method_label) {
                Ok(v) => v,
                Err(e) => return e,
            };
            let ret_compact: String = ret_ty_str.chars().filter(|c| !c.is_whitespace()).collect();
            let ret_is_never = ret_compact == "!";
            let ret_is_unit = ret_compact.is_empty() || ret_compact == "()" || ret_is_never;

            let mut resource_index = false;
            for (k, v) in &items {
                if k == "resource_encoding"
                    && let AttrVal::Str(s) = v
                    && s == "index"
                {
                    resource_index = true;
                }
            }

            let param_toks: Vec<TokenTree> = params_group.stream().into_iter().collect();
            let mut params = Vec::new();
            let mut has_receiver = false;
            for pchunk in split_top_level_commas(&param_toks) {
                let p_str = tokens_to_string(&pchunk);
                let compact: String = p_str.chars().filter(|c| !c.is_whitespace()).collect();
                if compact == "self"
                    || compact == "&self"
                    || compact == "&mutself"
                    || compact == "mutself"
                {
                    if compact == "self" || compact == "mutself" {
                        return compile_err(&format!(
                            "trait ABI method `{method_label}` must take `&self` or `&mut self` (by-value `self` is unsupported)"
                        ));
                    }
                    has_receiver = true;
                    continue;
                }
                let Some(colon_pos) = pchunk
                    .iter()
                    .position(|tt| matches!(tt, TokenTree::Punct(p) if p.as_char() == ':'))
                else {
                    return compile_err(&format!(
                        "expected `name: Type` in trait ABI method parameter for `{method_label}`"
                    ));
                };
                let name = match parse_param_name(&pchunk[..colon_pos], params.len()) {
                    Ok(v) => v,
                    Err(e) => return e,
                };
                let ty_str = tokens_to_string(&pchunk[colon_pos + 1..]);
                let kind = classify_param_kind(&ty_str);
                let resource_kind = if resource_index {
                    classify_resource_kind(&ty_str)
                } else {
                    None
                };
                params.push(MethodParam {
                    name,
                    ty_str,
                    kind,
                    resource_kind,
                });
            }
            if !has_receiver {
                return compile_err(&format!(
                    "trait ABI method `{method_label}` must have a `&self` or `&mut self` receiver"
                ));
            }

            let ParsedMethod { spec, aliases } = match parse_method_attrs(
                items,
                &trait_name,
                &rust_name,
                params,
                ret_ty_str,
                ret_is_unit,
                ret_is_never,
            ) {
                Ok(v) => v,
                Err(e) => return e,
            };

            let alias_ts: TokenStream =
                aliases.parse().expect("valid contract trait method aliases");
            transformed_body.extend(alias_ts);
            transformed_body.extend(kept_attrs);
            transformed_body.extend(item_tokens[..item_tokens.len() - 1].iter().cloned());
            if !has_body {
                let needs_abort = !ret_is_unit || ret_is_never;
                let body_ts: TokenStream = if needs_abort {
                    "puya_sdk::abort()".parse().expect("valid abort expr")
                } else {
                    TokenStream::new()
                };
                transformed_body.extend(std::iter::once(TokenTree::Group(Group::new(
                    Delimiter::Brace,
                    body_ts,
                ))));
            } else {
                transformed_body.extend(std::iter::once(
                    item_tokens[item_tokens.len() - 1].clone(),
                ));
            }
            specs.push(spec);
            i = item_end;
            continue;
        }

        // Unannotated trait item.
        if let Some(fn_idx) = find_trait_fn_keyword(item_tokens) {
            let has_body = matches!(
                item_tokens.last(),
                Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace
            );
            let helper_name = match item_tokens.get(fn_idx + 1) {
                Some(TokenTree::Ident(id)) => id.to_string(),
                _ => return compile_err("expected function name after `fn`"),
            };
            if !has_body {
                return compile_err(&format!(
                    "contract trait helper method `{trait_name}::{helper_name}` must have a default body; annotate ABI declarations with #[method] or use a supported storage handle return type for storage getters"
                ));
            }
            let is_generic = matches!(
                item_tokens.get(fn_idx + 2),
                Some(TokenTree::Punct(p)) if p.as_char() == '<'
            );
            let has_self_receiver = matches!(
                item_tokens.get(fn_idx + 2),
                Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis
                    && trait_has_object_safe_receiver(g)
            );
            if dyn_blocking_item.is_none() && (is_generic || !has_self_receiver) {
                dyn_blocking_item = Some(format!("helper method `{trait_name}::{helper_name}`"));
            }
        } else if dyn_blocking_item.is_none() {
            dyn_blocking_item = Some(format!(
                "non-function trait item in `{trait_name}`"
            ));
        }
        transformed_body.extend(kept_attrs);
        transformed_body.extend(item_tokens.iter().cloned());
        i = item_end;
    }

    let has_methods = !specs.is_empty();
    if has_methods && header_info.has_generics {
        return compile_err(&format!(
            "generic contract trait `{trait_name}` with #[method] items is not supported; keep generics on state-only contract traits"
        ));
    }
    if has_methods && header_info.has_where_clause {
        return compile_err(&format!(
            "`where` clauses on method-bearing contract trait `{trait_name}` are not supported by generated typed call clients"
        ));
    }
    if has_methods
        && header_info.has_supertraits
        && let Some(item_desc) = &dyn_blocking_item
    {
        return compile_err(&format!(
            "method-bearing contract trait `{trait_name}` with supertraits must be object-safe to generate typed call clients, but contains {item_desc}"
        ));
    }

    if has_methods {
        let mut dispatch = String::new();
        dispatch.push_str(
            "#[doc(hidden)]\n#[allow(unused_mut, unused_variables, dead_code)]\nfn __puya_contract_trait_dispatch(&mut self, __puya_selector: puya_sdk::Bytes) -> bool {\n",
        );
        let spec_refs: Vec<&AbiMethodSpec> = specs.iter().collect();
        emit_interface_abi_dispatch(
            &mut dispatch,
            "Self",
            &spec_refs,
            "        ",
            DispatchSelector::Var("__puya_selector"),
        );
        dispatch.push_str("}\n");
        let all_default_disallow = specs.iter().all(|spec| {
            spec.create_mode == CreateMode::Disallow
                && spec.on_completions.len() == 1
                && spec.on_completions[0] == "NoOp"
        });
        if all_default_disallow {
            dispatch.push_str(
                "#[doc(hidden)]\n#[allow(unused_mut, unused_variables, dead_code)]\nfn __puya_contract_trait_dispatch_unchecked(&mut self, __puya_selector: puya_sdk::Bytes) -> bool {\n",
            );
            emit_bucket_dispatch(
                &mut dispatch,
                "Self",
                &spec_refs,
                true,
                true,
                true,
                true,
                "        ",
                DispatchSelector::Var("__puya_selector"),
            );
            dispatch.push_str("}\n");
        }
        let dispatch_ts: TokenStream = dispatch
            .parse()
            .expect("valid contract trait dispatch method");
        transformed_body.extend(dispatch_ts);
    }

    let mut out = TokenStream::new();
    if !marker_defs.is_empty() {
        let marker_ts: TokenStream = marker_defs
            .parse()
            .expect("valid generated storage key marker definitions");
        out.extend(marker_ts);
    }
    let trait_attr_ts: TokenStream = trait_attrs
        .parse()
        .expect("valid generated contract trait metadata attributes");
    out.extend(trait_attr_ts);
    out.extend(tokens[..body_pos].iter().cloned());
    out.extend(std::iter::once(TokenTree::Group(Group::new(
        Delimiter::Brace,
        transformed_body,
    ))));
    out.extend(tokens[body_pos + 1..].iter().cloned());

    if has_methods {
        let vis_prefix = trait_vis_prefix(&tokens[..trait_pos]);
        match crate::abi_client::generate_trait_client(
            &trait_name,
            &vis_prefix,
            &specs,
            header_info.has_supertraits,
        ) {
            Ok(client_ts) => out.extend(client_ts),
            Err(e) => return e,
        }
    }
    out
}

/// Shared struct expansion for `#[contract]`.
///
/// Processes direct `#[state(...)]` storage handles, generates ZST storage key markers and
/// metadata doc aliases, and emits `__puya_init()`. Shared storage composition uses
/// `#[contract]` traits implemented for the contract instead of nested fields.
fn expand_state_struct(
    tokens: &[TokenTree],
    struct_pos: usize,
    name_str: &str,
    meta_attrs: String,
    ctx: &str,
) -> TokenStream {
    // Unit struct (`pub struct Foo;`)
    let body_idx = tokens[struct_pos + 2..]
        .iter()
        .position(|tt| matches!(tt, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace));

    let Some(rel_body_idx) = body_idx else {
        let mut out = meta_attrs;
        out.push_str(&tokens_to_string(tokens));
        out.push_str(&format!(
            "\nimpl {name_str} {{ #[inline(always)] pub fn __puya_init() -> Self {{ Self }} }}\n"
        ));
        return out.parse().expect("valid unit contract struct");
    };

    let body_pos = struct_pos + 2 + rel_body_idx;
    let TokenTree::Group(body_group) = &tokens[body_pos] else {
        unreachable!()
    };

    let body_tokens: Vec<TokenTree> = body_group.stream().into_iter().collect();
    let field_chunks = split_top_level_commas(&body_tokens);

    let mut cleaned_fields = Vec::new();
    let mut specs = Vec::new();
    let mut zst_key_defs = String::new();

    for chunk in field_chunks {
        let mut custom_key: Option<String> = None;
        let mut custom_name: Option<String> = None;
        let mut custom_key_type: Option<String> = None;
        let mut custom_value_type: Option<String> = None;
        let mut has_flatten_attr = false;
        let mut kept_tokens: Vec<TokenTree> = Vec::new();
        let mut i = 0;

        while i < chunk.len() {
            if let Some((attr_name, args, next)) = parse_outer_attr(&chunk, i) {
                if attr_name == "state" {
                    if let Some(arg_toks) = args {
                        match parse_state_attr_options(&arg_toks, "struct field", false) {
                            Ok(opts) => {
                                if let Some(val) = opts.key {
                                    custom_key = Some(val);
                                }
                                if let Some(val) = opts.name {
                                    custom_name = Some(val);
                                }
                                if let Some(val) = opts.key_type {
                                    custom_key_type = Some(val);
                                }
                                if let Some(val) = opts.value_type {
                                    custom_value_type = Some(val);
                                }
                            }
                            Err(e) => return e,
                        }
                    }
                    i = next;
                    continue;
                }
                if attr_name == "flatten" {
                    has_flatten_attr = true;
                    i = next;
                    continue;
                }
                kept_tokens.extend_from_slice(&chunk[i..next]);
                i = next;
                continue;
            }
            kept_tokens.push(chunk[i].clone());
            i += 1;
        }

        // Find `field_name : field_ty` inside `kept_tokens`.
        let mut j = 0;
        while j < kept_tokens.len() {
            if let Some((_, _, next)) = parse_outer_attr(&kept_tokens, j) {
                j = next;
                continue;
            }
            if matches!(&kept_tokens[j], TokenTree::Ident(id) if id.to_string() == "pub") {
                j += 1;
                if j < kept_tokens.len()
                    && matches!(&kept_tokens[j], TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis)
                {
                    j += 1;
                }
                continue;
            }
            break;
        }

        if j + 2 >= kept_tokens.len()
            || !matches!(&kept_tokens[j], TokenTree::Ident(_))
            || !matches!(&kept_tokens[j + 1], TokenTree::Punct(p) if p.as_char() == ':')
        {
            return compile_err(&format!("{ctx} could not parse struct field"));
        }

        let rust_field_name = kept_tokens[j].to_string();
        let field_name = strip_raw_ident(&rust_field_name).to_string();
        let ty_tokens = &kept_tokens[j + 2..];
        let key = custom_key.unwrap_or_else(|| field_name.clone());
        let escaped_key = escape_attr_string(&key);
        let kind_opt = classify_storage_type(ty_tokens);

        if has_flatten_attr {
            return compile_err(&format!(
                "`#[flatten]` is no longer supported on contract field `{field_name}`; declare shared storage as an `#[puya_sdk::contract]` trait with `#[state]` getters and implement it for the contract"
            ));
        }

        let zst_key_ident = format!("__PuyaKey_{name_str}_{field_name}");
        let (ctor_expr, rewritten_ty) =
            rewrite_storage_handle_type(kind_opt, ty_tokens, &zst_key_ident, &escaped_key);

        if let Some(new_ty) = rewritten_ty {
            kept_tokens.truncate(j + 2);
            kept_tokens.extend(new_ty);
            zst_key_defs.push_str(&zst_key_def(&zst_key_ident, &escaped_key));
        }

        let spec = StorageFieldSpec {
            rust_field_name,
            field_name,
            kind: kind_opt.unwrap_or("other"),
            ctor_expr,
            key,
            name: custom_name,
            key_type: custom_key_type,
            value_type: custom_value_type,
        };

        specs.push(spec);
        cleaned_fields.push(kept_tokens);
    }

    // Reconstruct struct with `#[doc(alias = ...)]` metadata attributes (in field declaration
    // order).
    let mut alias_attrs = meta_attrs;
    for spec in &specs {
        if spec.kind != "other" {
            alias_attrs.push_str(&storage_metadata_aliases(
                &spec.field_name,
                spec.kind,
                &spec.key,
                spec.name.as_deref(),
                spec.key_type.as_deref(),
                spec.value_type.as_deref(),
            ));
        }
    }

    let mut reconstructed = TokenStream::new();
    if !zst_key_defs.is_empty() {
        let key_ts: TokenStream = zst_key_defs.parse().expect("valid ZST storage key defs");
        reconstructed.extend(key_ts);
    }
    let alias_ts: TokenStream = alias_attrs.parse().expect("valid contract alias attrs");
    reconstructed.extend(alias_ts);
    reconstructed.extend(tokens[..body_pos].iter().cloned());

    let mut new_body = TokenStream::new();
    for field_toks in cleaned_fields {
        new_body.extend(field_toks);
        new_body.extend(std::iter::once(TokenTree::Punct(Punct::new(',', Spacing::Alone))));
    }
    reconstructed.extend(std::iter::once(TokenTree::Group(Group::new(
        Delimiter::Brace,
        new_body,
    ))));
    reconstructed.extend(tokens[body_pos + 1..].iter().cloned());

    let mut init_fields = String::new();
    for spec in &specs {
        init_fields.push_str(&format!(
            "            {}: {},\n",
            spec.rust_field_name, spec.ctor_expr
        ));
    }
    let init_impl = format!(
        r#"
impl {name_str} {{
    #[inline(always)]
    pub fn __puya_init() -> Self {{
        Self {{
{init_fields}        }}
    }}
}}
"#
    );
    let init_ts: TokenStream = init_impl.parse().expect("valid __puya_init impl");
    reconstructed.extend(init_ts);
    reconstructed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParamKind {
    Abi,
    TxnPayment,
    TxnKeyReg,
    TxnAssetConfig,
    TxnAssetTransfer,
    TxnAssetFreeze,
    TxnAppCall,
    TxnAny,
}

#[derive(Clone, Debug)]
pub(crate) struct MethodParam {
    pub(crate) name: String,
    pub(crate) ty_str: String,
    pub(crate) kind: ParamKind,
    pub(crate) resource_kind: Option<&'static str>, // "account" | "asset" | "application"
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CreateMode {
    Disallow,
    Require,
    Allow,
}

impl CreateMode {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            CreateMode::Disallow => "disallow",
            CreateMode::Require => "require",
            CreateMode::Allow => "allow",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct AbiMethodSpec {
    pub(crate) rust_name: String,
    pub(crate) create_mode: CreateMode,
    pub(crate) on_completions: Vec<String>,
    pub(crate) params: Vec<MethodParam>,
    pub(crate) ret_ty_str: String,
    pub(crate) ret_is_unit: bool,
    pub(crate) ret_is_never: bool,
    pub(crate) explicit_selector: Option<(String, [u8; 4])>,
    pub(crate) validate_encoding: bool,
}

#[derive(Clone, Debug)]
struct BareMethodSpec {
    rust_name: String,
    create_mode: CreateMode,
    clear: bool,
    on_completions: Vec<String>,
}

pub(crate) fn classify_param_kind(ty_str: &str) -> ParamKind {
    let s: String = ty_str.chars().filter(|c| !c.is_whitespace()).collect();
    let base = s.rsplit("::").next().unwrap_or(s.as_str());
    match base {
        "PaymentTxn" | "PaymentTransaction" => ParamKind::TxnPayment,
        "KeyRegTxn" | "KeyRegistrationTransaction" => ParamKind::TxnKeyReg,
        "AssetConfigTxn" | "AssetConfigTransaction" => ParamKind::TxnAssetConfig,
        "AssetTransferTxn" | "AssetTransferTransaction" => ParamKind::TxnAssetTransfer,
        "AssetFreezeTxn" | "AssetFreezeTransaction" => ParamKind::TxnAssetFreeze,
        "AppCallTxn" | "ApplicationCallTransaction" => ParamKind::TxnAppCall,
        "Transaction" | "AnyTxn" => ParamKind::TxnAny,
        _ => ParamKind::Abi,
    }
}

pub(crate) fn classify_resource_kind(ty_str: &str) -> Option<&'static str> {
    let s: String = ty_str.chars().filter(|c| !c.is_whitespace()).collect();
    if s.contains('<') || s.starts_with('(') || s.starts_with('[') {
        return None;
    }
    let base = s.rsplit("::").next().unwrap_or(s.as_str());
    match base {
        "Address" => Some("account"),
        "AssetId" => Some("asset"),
        "AppId" => Some("application"),
        _ => None,
    }
}

/// Extracts a parameter binding name (the last identifier before `:`) from a parameter chunk.
pub(crate) fn parse_param_name(tokens: &[TokenTree], index: usize) -> Result<String, TokenStream> {
    tokens
        .iter()
        .rev()
        .find_map(|tt| match tt {
            TokenTree::Ident(id) => Some(id.to_string()),
            _ => None,
        })
        .ok_or_else(|| {
            compile_err(&format!(
                "expected parameter name before `:` in ABI method parameter {index}"
            ))
        })
}

/// Parses the optional `-> Type` return type from tokens after the parameter list, rejecting
/// unsupported method headers (generic methods are detected separately at the parameter list).
pub(crate) fn parse_method_return_type(
    after_params: &[TokenTree],
    label: &str,
) -> Result<String, TokenStream> {
    if after_params
        .iter()
        .any(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "where"))
    {
        return Err(compile_err(&format!(
            "`where` clauses on ABI method `{label}` are not supported by generated typed call clients"
        )));
    }
    if after_params.is_empty() {
        return Ok(String::new());
    }
    if after_params.len() >= 2
        && matches!(&after_params[0], TokenTree::Punct(p) if p.as_char() == '-')
        && matches!(&after_params[1], TokenTree::Punct(p) if p.as_char() == '>')
    {
        Ok(tokens_to_string(&after_params[2..]))
    } else {
        Err(compile_err(&format!(
            "unsupported ABI method header on `{label}`; expected `fn name(...) [-> Ret]` with no `where` clause"
        )))
    }
}

/// Returns the method parameter-list group, rejecting generic ABI methods with a clear error.
pub(crate) fn method_params_group<'a>(
    tokens: &'a [TokenTree],
    fn_idx: usize,
    label: &str,
) -> Result<&'a Group, TokenStream> {
    match tokens.get(fn_idx + 2) {
        Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis => Ok(g),
        Some(TokenTree::Punct(p)) if p.as_char() == '<' => Err(compile_err(&format!(
            "generic ABI method `{label}` is not supported by generated typed call clients"
        ))),
        _ => Err(compile_err(&format!(
            "expected parameter list `(...)` on ABI method `{label}`"
        ))),
    }
}

/// Rejects method header qualifiers unsupported by ABI method routing/client generation.
pub(crate) fn reject_method_qualifiers(
    header: &[TokenTree],
    label: &str,
) -> Result<(), TokenStream> {
    for tt in header {
        if let TokenTree::Ident(id) = tt {
            let name = id.to_string();
            if matches!(
                name.as_str(),
                "async" | "unsafe" | "const" | "extern" | "default"
            ) {
                return Err(compile_err(&format!(
                    "`{name}` ABI method `{label}` is not supported by generated typed call clients"
                )));
            }
        }
    }
    Ok(())
}

fn on_completion_const(name: &str) -> Option<&'static str> {
    match name {
        "NoOp" | "no_op" => Some("puya_sdk::OnCompletion::NoOp as u64"),
        "OptIn" | "opt_in" => Some("puya_sdk::OnCompletion::OptIn as u64"),
        "CloseOut" | "close_out" => Some("puya_sdk::OnCompletion::CloseOut as u64"),
        "ClearState" | "clear_state" => Some("puya_sdk::OnCompletion::ClearState as u64"),
        "UpdateApplication" | "update" => Some("puya_sdk::OnCompletion::UpdateApplication as u64"),
        "DeleteApplication" | "delete" => Some("puya_sdk::OnCompletion::DeleteApplication as u64"),
        _ => None,
    }
}

pub(crate) fn canonical_oc_name(name: &str) -> Option<&'static str> {
    match name {
        "NoOp" | "no_op" => Some("NoOp"),
        "OptIn" | "opt_in" => Some("OptIn"),
        "CloseOut" | "close_out" => Some("CloseOut"),
        "ClearState" | "clear_state" => Some("ClearState"),
        "UpdateApplication" | "update" => Some("UpdateApplication"),
        "DeleteApplication" | "delete" => Some("DeleteApplication"),
        _ => None,
    }
}

fn expand_contract_impl(
    attr_tokens: &[TokenTree],
    tokens: &[TokenTree],
    impl_pos: usize,
) -> TokenStream {
    // Expect `impl <TypeName> { <items...> }`.
    let Some(TokenTree::Ident(ty_name)) = tokens.get(impl_pos + 1) else {
        return compile_err("#[puya_macros::contract] expected `impl ContractName { ... }`");
    };
    let contract_name = ty_name.to_string();
    let mut display_contract_name = contract_name.clone();
    for (k, v) in parse_attr_items(attr_tokens) {
        match (k.as_str(), v) {
            ("name", AttrVal::Str(s)) => display_contract_name = s,
            ("interfaces", _) => {
                return compile_err(
                    "`interfaces = [...]` was removed from `#[contract]`; implement the contract trait for this contract instead (implemented contract traits are discovered automatically)",
                );
            }
            ("method_order", _) => {
                return compile_err(
                    "`method_order` is no longer supported in `#[contract]`; remove it. ARC-56 methods are compared order-insensitively by name.",
                );
            }
            ("key_type", AttrVal::Str(_)) => {}
            _ => {}
        }
    }

    let Some(body_rel) = tokens[impl_pos + 2..]
        .iter()
        .position(|tt| matches!(tt, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace))
    else {
        return compile_err("#[puya_macros::contract] expected `{ ... }` impl body");
    };
    let body_pos = impl_pos + 2 + body_rel;
    let TokenTree::Group(body_group) = &tokens[body_pos] else {
        unreachable!()
    };

    let body_tokens: Vec<TokenTree> = body_group.stream().into_iter().collect();

    let mut new_impl_body = TokenStream::new();
    let mut abi_methods: Vec<AbiMethodSpec> = Vec::new();
    let mut bare_methods: Vec<BareMethodSpec> = Vec::new();
    let mut init_method: Option<String> = None;
    let mut custom_approval: Option<bool> = None; // Some(returns_bool)

    // Walk items inside the `impl { ... }` block.
    let mut i = 0;
    while i < body_tokens.len() {
        let item_start = i;
        let mut method_attr: Option<Vec<(String, AttrVal)>> = None;
        let mut bare_attr: Option<Vec<(String, AttrVal)>> = None;
        let mut is_init_attr = false;
        let mut kept_attrs: Vec<TokenTree> = Vec::new();

        // Collect attributes on this impl item.
        while i < body_tokens.len() {
            if let Some((attr_name, args, next)) = parse_outer_attr(&body_tokens, i) {
                if attr_name == "method" {
                    method_attr = Some(args.map(|a| parse_attr_items(&a)).unwrap_or_default());
                    i = next;
                    continue;
                }
                if attr_name == "bare" {
                    bare_attr = Some(args.map(|a| parse_attr_items(&a)).unwrap_or_default());
                    i = next;
                    continue;
                }
                if attr_name == "init" {
                    is_init_attr = true;
                    i = next;
                    continue;
                }
                kept_attrs.extend_from_slice(&body_tokens[i..next]);
                i = next;
                continue;
            }
            break;
        }

        // Find end of this item (either a `{ ... }` block for a fn, or `;` for const/type).
        let sig_start = i;
        let mut item_end = i;
        let mut is_fn = false;
        let mut fn_pos = None;
        while item_end < body_tokens.len() {
            match &body_tokens[item_end] {
                TokenTree::Ident(id) if id.to_string() == "fn" && fn_pos.is_none() => {
                    is_fn = true;
                    fn_pos = Some(item_end);
                    item_end += 1;
                }
                TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
                    item_end += 1;
                    break;
                }
                TokenTree::Punct(p) if p.as_char() == ';' => {
                    item_end += 1;
                    break;
                }
                _ => item_end += 1,
            }
        }

        if item_end == item_start {
            break;
        }

        if is_init_attr {
            if !is_fn {
                return compile_err("#[init] can only be applied to `fn` items");
            }
            let fn_idx = fn_pos.unwrap();
            let Some(TokenTree::Ident(fn_name_ident)) = body_tokens.get(fn_idx + 1) else {
                return compile_err("expected function name after `fn`");
            };
            init_method = Some(fn_name_ident.to_string());
            new_impl_body.extend(kept_attrs);
            new_impl_body.extend(body_tokens[sig_start..item_end].iter().cloned());
            i = item_end;
            continue;
        }

        // If this item has neither `#[method]` nor `#[bare]`, check for `fn approval_program`
        // override and pass through unchanged.
        if method_attr.is_none() && bare_attr.is_none() {
            if is_fn
                && let Some(fn_idx) = fn_pos
                && let Some(TokenTree::Ident(fn_name_ident)) = body_tokens.get(fn_idx + 1)
                && fn_name_ident.to_string() == "approval_program"
            {
                let body_brace_idx = item_end - 1;
                let after_params = &body_tokens[fn_idx + 3..body_brace_idx];
                let ret_ty_str = if after_params.len() >= 2
                    && matches!(&after_params[0], TokenTree::Punct(p) if p.as_char() == '-')
                    && matches!(&after_params[1], TokenTree::Punct(p) if p.as_char() == '>')
                {
                    tokens_to_string(&after_params[2..])
                } else {
                    String::new()
                };
                let ret_compact: String = ret_ty_str.chars().filter(|c| !c.is_whitespace()).collect();
                custom_approval = Some(ret_compact == "bool");
            }
            new_impl_body.extend(kept_attrs);
            new_impl_body.extend(body_tokens[sig_start..item_end].iter().cloned());
            i = item_end;
            continue;
        }

        if !is_fn {
            return compile_err("#[method] and #[bare] can only be applied to `fn` items");
        }

        let fn_idx = fn_pos.unwrap();
        let Some(TokenTree::Ident(fn_name_ident)) = body_tokens.get(fn_idx + 1) else {
            return compile_err("expected function name after `fn`");
        };
        let rust_name = fn_name_ident.to_string();

        // Find parameter list `(...)` and validate the method header.
        let method_label = format!("{display_contract_name}::{rust_name}");
        if let Err(e) =
            reject_method_qualifiers(&body_tokens[sig_start..fn_idx], &method_label)
        {
            return e;
        }
        let params_group = match method_params_group(&body_tokens, fn_idx, &method_label) {
            Ok(g) => g,
            Err(e) => return e,
        };

        // Parse optional return type (`-> Type`) before the `{ ... }` body.
        let body_brace_idx = item_end - 1;
        let after_params = &body_tokens[fn_idx + 3..body_brace_idx];
        let ret_ty_str = match parse_method_return_type(after_params, &method_label) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let ret_compact: String = ret_ty_str.chars().filter(|c| !c.is_whitespace()).collect();
        let ret_is_never = ret_compact == "!";
        let ret_is_unit = ret_compact.is_empty() || ret_compact == "()" || ret_is_never;

        if let Some(items) = method_attr {
            let mut resource_index = false;
            for (k, v) in &items {
                if k == "resource_encoding"
                    && let AttrVal::Str(s) = v
                    && s == "index"
                {
                    resource_index = true;
                }
            }

            // Parse parameters (skipping `&self` / `&mut self` / `self`).
            let param_toks: Vec<TokenTree> = params_group.stream().into_iter().collect();
            let mut params = Vec::new();
            for pchunk in split_top_level_commas(&param_toks) {
                let p_str = tokens_to_string(&pchunk);
                let compact: String = p_str.chars().filter(|c| !c.is_whitespace()).collect();
                if compact == "self"
                    || compact == "&self"
                    || compact == "&mutself"
                    || compact == "mutself"
                {
                    continue;
                }
                let Some(colon_pos) = pchunk
                    .iter()
                    .position(|tt| matches!(tt, TokenTree::Punct(p) if p.as_char() == ':'))
                else {
                    return compile_err("expected `name: Type` in contract method parameter");
                };
                let name = match parse_param_name(&pchunk[..colon_pos], params.len()) {
                    Ok(v) => v,
                    Err(e) => return e,
                };
                let ty_str = tokens_to_string(&pchunk[colon_pos + 1..]);
                let kind = classify_param_kind(&ty_str);
                let resource_kind = if resource_index {
                    classify_resource_kind(&ty_str)
                } else {
                    None
                };
                params.push(MethodParam {
                    name,
                    ty_str,
                    kind,
                    resource_kind,
                });
            }

            let ParsedMethod { spec, aliases } = match parse_method_attrs(
                items,
                &display_contract_name,
                &rust_name,
                params,
                ret_ty_str,
                ret_is_unit,
                ret_is_never,
            ) {
                Ok(v) => v,
                Err(e) => return e,
            };
            let alias_ts: TokenStream = aliases.parse().expect("valid abi method aliases");
            new_impl_body.extend(alias_ts);
            new_impl_body.extend(kept_attrs);
            new_impl_body.extend(body_tokens[sig_start..item_end].iter().cloned());

            abi_methods.push(spec);
        } else if let Some(items) = bare_attr {
            let mut create_mode = CreateMode::Disallow;
            let mut clear = false;
            let mut on_completions: Vec<String> = Vec::new();

            for (k, v) in items {
                match (k.as_str(), v) {
                    ("create", AttrVal::Flag) => create_mode = CreateMode::Require,
                    ("create", AttrVal::Str(s)) => match s.as_str() {
                        "require" | "true" => create_mode = CreateMode::Require,
                        "allow" => create_mode = CreateMode::Allow,
                        "disallow" | "false" => create_mode = CreateMode::Disallow,
                        other => {
                            return compile_err(&format!(
                                "unknown create mode `{other}` in #[bare]"
                            ));
                        }
                    },
                    ("clear" | "clear_state", AttrVal::Flag) => clear = true,
                    ("allow_actions", AttrVal::List(list)) => {
                        for item in list {
                            let trimmed = item.trim();
                            if let Some(canon) = canonical_oc_name(trimmed) {
                                on_completions.push(canon.to_string());
                            } else {
                                return compile_err(&format!(
                                    "unknown allow_actions entry `{trimmed}` in #[bare]"
                                ));
                            }
                        }
                    }
                    ("allow_actions", AttrVal::Str(val))
                    | ("on_completion", AttrVal::Str(val)) => {
                        for oc in val.split(',') {
                            let trimmed = oc.trim();
                            if let Some(canon) = canonical_oc_name(trimmed) {
                                on_completions.push(canon.to_string());
                            } else {
                                return compile_err(&format!(
                                    "unknown on_completion `{trimmed}` in #[bare]"
                                ));
                            }
                        }
                    }
                    (other, AttrVal::Flag) => {
                        if let Some(canon) = canonical_oc_name(other) {
                            on_completions.push(canon.to_string());
                        } else {
                            return compile_err(&format!("unknown option `{other}` in #[bare]"));
                        }
                    }
                    (other, _) => {
                        return compile_err(&format!("unknown option `{other}` in #[bare]"));
                    }
                }
            }
            if on_completions.is_empty() && !clear {
                on_completions.push("NoOp".to_string());
            }

            let oc_list = on_completions.join(",");
            let create_str = create_mode.as_str();
            let alias = format!(
                "#[doc(alias = \"__puya_bare_action:{display_contract_name}:{create_str}:{clear}:{oc_list}\")]\n"
            );
            let alias_ts: TokenStream = alias.parse().expect("valid bare action alias");
            new_impl_body.extend(alias_ts);
            new_impl_body.extend(kept_attrs);
            new_impl_body.extend(body_tokens[sig_start..item_end].iter().cloned());

            bare_methods.push(BareMethodSpec {
                rust_name,
                create_mode,
                clear,
                on_completions,
            });
        }

        i = item_end;
    }

    // Generate inherent typed call clients (`Contract::__puya_call_<method>`) from the
    // declared `#[method]` signatures.
    match crate::abi_client::generate_contract_clients(&contract_name, &abi_methods) {
        Ok(ts) => new_impl_body.extend(ts),
        Err(e) => return e,
    }

    // Reconstruct the `impl ContractName { ... }` block.
    let mut out = TokenStream::new();
    out.extend(tokens[..body_pos].iter().cloned());
    out.extend(std::iter::once(TokenTree::Group(Group::new(
        Delimiter::Brace,
        new_impl_body,
    ))));
    out.extend(tokens[body_pos + 1..].iter().cloned());

    // Generate the ARC-4 approval router and clear-state entry point.
    let router = generate_router(
        &contract_name,
        &abi_methods,
        &bare_methods,
        init_method.as_deref(),
        custom_approval,
    );
    let router_ts: TokenStream = router.parse().expect("valid generated ARC-4 router");
    out.extend(router_ts);
    out
}

fn generate_oc_condition_with_expr(oc_expr: &str, on_completions: &[String]) -> String {
    let mut parts = Vec::new();
    for oc in on_completions {
        if let Some(c) = on_completion_const(oc) {
            parts.push(format!("{oc_expr} == {c}"));
        }
    }
    if parts.is_empty() {
        "true".to_string()
    } else {
        parts.join(" || ")
    }
}

fn emit_single_abi_arg_decode(
    code: &mut String,
    arg_var: &str,
    param: &MethodParam,
    app_arg_idx: usize,
    validate_encoding: bool,
    indent: &str,
) {
    if let Some(res_kind) = param.resource_kind {
        let decode_fn = if validate_encoding {
            "arc4_decode"
        } else {
            "arc4_decode_unchecked"
        };
        let lookup = match res_kind {
            "account" => "puya_sdk::tx::accounts",
            "asset" => "puya_sdk::tx::assets",
            "application" => "puya_sdk::tx::applications",
            _ => unreachable!(),
        };
        code.push_str(&format!(
            "{indent}let {arg_var} = {lookup}(<u8 as puya_sdk::Arc4Codec>::{decode_fn}(puya_sdk::tx::app_arg({app_arg_idx})) as u64);\n"
        ));
    } else {
        let decode_fn = if validate_encoding {
            "arc4_decode"
        } else {
            "arc4_decode_unchecked"
        };
        code.push_str(&format!(
            "{indent}let {arg_var} = <{} as puya_sdk::Arc4Codec>::{decode_fn}(puya_sdk::tx::app_arg({app_arg_idx}));\n",
            param.ty_str
        ));
    }
}

pub(crate) fn emit_abi_method_body(
    code: &mut String,
    contract_name: &str,
    m: &AbiMethodSpec,
    check_oc: bool,
    use_self_ref: bool,
    return_bool: bool,
    indent: &str,
) {
    if check_oc {
        if m.on_completions.len() <= 1 {
            let cond = generate_oc_condition_with_expr(
                "puya_sdk::tx::on_completion()",
                &m.on_completions,
            );
            code.push_str(&format!("{indent}puya_sdk::assert({cond});\n"));
        } else {
            code.push_str(&format!("{indent}let __puya_oc = puya_sdk::tx::on_completion();\n"));
            let cond = generate_oc_condition_with_expr("__puya_oc", &m.on_completions);
            code.push_str(&format!("{indent}puya_sdk::assert({cond});\n"));
        }
    }

    let txn_indices: Vec<usize> = m
        .params
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind != ParamKind::Abi)
        .map(|(i, _)| i)
        .collect();
    let abi_indices: Vec<usize> = m
        .params
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind == ParamKind::Abi)
        .map(|(i, _)| i)
        .collect();

    // Decode preceding group transaction arguments (if any). Callers emit the preceding
    // transactions in method declaration order before the application call, so the first
    // declared txn param is at `group_index - total_txns` and the last at `group_index - 1`.
    let total_txns = txn_indices.len();
    for (txn_pos, &param_idx) in txn_indices.iter().enumerate() {
        let offset = total_txns - txn_pos;
        let param = &m.params[param_idx];
        let arg_var = format!("__puya_arg_{param_idx}");
        code.push_str(&format!(
            "{indent}let {arg_var} = <{}>::from_group_index(puya_sdk::tx::group_index() - {offset});\n",
            param.ty_str
        ));
    }

    // Decode ARC-4 ABI arguments (packing args 14.. into slot 15 tuple when > 15 ABI args).
    if abi_indices.len() <= 15 {
        for (abi_pos, &param_idx) in abi_indices.iter().enumerate() {
            let arg_var = format!("__puya_arg_{param_idx}");
            emit_single_abi_arg_decode(
                code,
                &arg_var,
                &m.params[param_idx],
                abi_pos + 1,
                m.validate_encoding,
                indent,
            );
        }
    } else {
        for (abi_pos, &param_idx) in abi_indices[..14].iter().enumerate() {
            let arg_var = format!("__puya_arg_{param_idx}");
            emit_single_abi_arg_decode(
                code,
                &arg_var,
                &m.params[param_idx],
                abi_pos + 1,
                m.validate_encoding,
                indent,
            );
        }
        let packed_indices = &abi_indices[14..];
        let tuple_tys: Vec<String> = packed_indices
            .iter()
            .map(|&idx| {
                if m.params[idx].resource_kind.is_some() {
                    "u8".to_string()
                } else {
                    m.params[idx].ty_str.clone()
                }
            })
            .collect();
        let decode_fn = if m.validate_encoding {
            "arc4_decode"
        } else {
            "arc4_decode_unchecked"
        };
        code.push_str(&format!(
            "{indent}let __puya_packed_tail = <({},) as puya_sdk::Arc4Codec>::{decode_fn}(puya_sdk::tx::app_arg(15));\n",
            tuple_tys.join(", ")
        ));
        for (t_idx, &param_idx) in packed_indices.iter().enumerate() {
            let arg_var = format!("__puya_arg_{param_idx}");
            if let Some(res_kind) = m.params[param_idx].resource_kind {
                let lookup = match res_kind {
                    "account" => "puya_sdk::tx::accounts",
                    "asset" => "puya_sdk::tx::assets",
                    "application" => "puya_sdk::tx::applications",
                    _ => unreachable!(),
                };
                code.push_str(&format!(
                    "{indent}let {arg_var} = {lookup}(__puya_packed_tail.{t_idx} as u64);\n"
                ));
            } else {
                code.push_str(&format!(
                    "{indent}let {arg_var} = __puya_packed_tail.{t_idx};\n"
                ));
            }
        }
    }

    let receiver = if use_self_ref {
        "self"
    } else {
        code.push_str(&format!(
            "{indent}#[allow(unused_mut)]\n{indent}let mut __puya_self = {contract_name}::__puya_init();\n"
        ));
        "__puya_self"
    };

    let call_args: Vec<String> = (0..m.params.len())
        .map(|idx| format!("__puya_arg_{idx}"))
        .collect();
    let args_joined = call_args.join(", ");
    let ret_ok = if return_bool { "true" } else { "1" };
    if m.ret_is_never {
        code.push_str(&format!("{indent}{receiver}.{}({args_joined});\n", m.rust_name));
    } else {
        if m.ret_is_unit {
            code.push_str(&format!("{indent}{receiver}.{}({args_joined});\n", m.rust_name));
        } else {
            code.push_str(&format!(
                "{indent}let __puya_res = {receiver}.{}({args_joined});\n",
                m.rust_name
            ));
            code.push_str(&format!("{indent}puya_sdk::arc4::log_return(__puya_res);\n"));
        }
        code.push_str(&format!("{indent}return {ret_ok};\n"));
    }
}

pub(crate) fn emit_selector_expr(contract_name: &str, m: &AbiMethodSpec) -> String {
    if let Some((_, [s0, s1, s2, s3])) = &m.explicit_selector {
        format!("puya_sdk::Bytes::from_slice(&[0x{s0:02x}, 0x{s1:02x}, 0x{s2:02x}, 0x{s3:02x}])")
    } else {
        format!(
            "puya_sdk::intrinsics::arc4_method_selector({contract_name}::{})",
            m.rust_name
        )
    }
}

pub(crate) fn emit_selector_comment(code: &mut String, indent: &str, m: &AbiMethodSpec) {
    if let Some((sig, [s0, s1, s2, s3])) = &m.explicit_selector {
        code.push_str(&format!(
            "{indent}// ARC-4 `{sig}` -> 0x{s0:02x}{s1:02x}{s2:02x}{s3:02x}\n"
        ));
    }
}

#[derive(Clone, Copy)]
pub(crate) enum DispatchSelector<'a> {
    /// Fetch `puya_sdk::tx::app_arg(0)` locally where needed.
    AppArg,
    /// Use an already-bound selector variable (e.g. `__puya_selector`).
    Var(&'a str),
}

#[derive(Clone, Debug)]
struct OcMethodGroup<'a> {
    on_completions: Vec<String>,
    methods: Vec<&'a AbiMethodSpec>,
}

fn is_default_noop_oc(ocs: &[String]) -> bool {
    ocs.len() == 1 && ocs[0] == "NoOp"
}

fn group_abi_methods_by_oc<'a>(methods: &[&'a AbiMethodSpec]) -> Vec<OcMethodGroup<'a>> {
    let mut groups: Vec<OcMethodGroup<'a>> = Vec::new();
    for &m in methods {
        if let Some(group) = groups
            .iter_mut()
            .find(|group| group.on_completions == m.on_completions)
        {
            group.methods.push(m);
        } else {
            groups.push(OcMethodGroup {
                on_completions: m.on_completions.clone(),
                methods: vec![m],
            });
        }
    }
    groups
}

fn emit_oc_assert(code: &mut String, on_completions: &[String], indent: &str) {
    if on_completions.len() <= 1 {
        let cond = generate_oc_condition_with_expr("puya_sdk::tx::on_completion()", on_completions);
        code.push_str(&format!("{indent}puya_sdk::assert({cond});\n"));
    } else {
        code.push_str(&format!(
            "{indent}let __puya_oc = puya_sdk::tx::on_completion();\n"
        ));
        let cond = generate_oc_condition_with_expr("__puya_oc", on_completions);
        code.push_str(&format!("{indent}puya_sdk::assert({cond});\n"));
    }
}

fn emit_single_create_check_return_false(code: &mut String, mode: CreateMode, indent: &str) {
    match mode {
        CreateMode::Require => {
            code.push_str(&format!(
                "{indent}if puya_sdk::tx::application_id() != 0 {{ return false; }}\n"
            ));
        }
        CreateMode::Disallow => {
            code.push_str(&format!(
                "{indent}if puya_sdk::tx::application_id() == 0 {{ return false; }}\n"
            ));
        }
        CreateMode::Allow => {}
    }
}

fn emit_single_create_check_assert(code: &mut String, mode: CreateMode, indent: &str) {
    match mode {
        CreateMode::Require => {
            code.push_str(&format!(
                "{indent}puya_sdk::assert(puya_sdk::tx::application_id() == 0);\n"
            ));
        }
        CreateMode::Disallow => {
            code.push_str(&format!(
                "{indent}puya_sdk::assert(puya_sdk::tx::application_id() != 0);\n"
            ));
        }
        CreateMode::Allow => {}
    }
}

fn emit_never_return(
    code: &mut String,
    m: &AbiMethodSpec,
    return_bool: bool,
    add_never_return: bool,
    indent: &str,
) {
    if add_never_return && m.ret_is_never {
        let ret_ok = if return_bool { "true" } else { "1" };
        code.push_str(&format!("{indent}return {ret_ok};\n"));
    }
}

fn emit_single_method_route_inner(
    code: &mut String,
    contract_name: &str,
    m: &AbiMethodSpec,
    use_self_ref: bool,
    return_bool: bool,
    add_never_return: bool,
    indent: &str,
) {
    if return_bool {
        // Create-mode mismatches in bool-returning routers must fall back (`false`), even
        // when the completion action is also wrong; matched methods with a wrong action
        // still trap via the OC assertion.
        emit_single_create_check_return_false(code, m.create_mode, indent);
        emit_oc_assert(code, &m.on_completions, indent);
    } else {
        emit_oc_assert(code, &m.on_completions, indent);
        emit_single_create_check_assert(code, m.create_mode, indent);
    }
    emit_abi_method_body(
        code,
        contract_name,
        m,
        false,
        use_self_ref,
        return_bool,
        indent,
    );
    emit_never_return(code, m, return_bool, add_never_return, indent);
}

fn emit_standard_trait_dispatch_check(code: &mut String, contract_name: &str, indent: &str) {
    code.push_str(&format!(
        "{indent}{{ let mut __puya_traits_self = {contract_name}::__puya_init(); if puya_sdk::intrinsics::__puya_contract_traits_dispatch::<{contract_name}>(&mut __puya_traits_self, puya_sdk::tx::app_arg(0)) {{ return 1; }} }}\n"
    ));
}

fn emit_checked_trait_dispatch_check(code: &mut String, contract_name: &str, indent: &str) {
    code.push_str(&format!(
        "{indent}{{ let mut __puya_traits_self = {contract_name}::__puya_init(); if puya_sdk::intrinsics::__puya_contract_traits_dispatch_checked::<{contract_name}>(&mut __puya_traits_self, puya_sdk::tx::app_arg(0)) {{ return 1; }} }}\n"
    ));
}

fn emit_standard_trait_fallback(code: &mut String, contract_name: &str, indent: &str) {
    emit_standard_trait_dispatch_check(code, contract_name, indent);
    code.push_str(&format!("{indent}puya_sdk::abort();\n"));
}

fn emit_bool_trait_fallback(code: &mut String, contract_name: &str, indent: &str) {
    code.push_str(&format!(
        "{indent}if puya_sdk::intrinsics::__puya_contract_traits_dispatch::<{contract_name}>(self, puya_sdk::tx::app_arg(0)) {{ return true; }}\n{indent}return false;\n"
    ));
}

fn emit_router_dispatch_fail(
    code: &mut String,
    contract_name: &str,
    return_bool: bool,
    indent: &str,
) {
    if return_bool {
        code.push_str(&format!("{indent}return false;\n"));
    } else {
        emit_standard_trait_fallback(code, contract_name, indent);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_bucket_dispatch(
    code: &mut String,
    contract_name: &str,
    methods: &[&AbiMethodSpec],
    use_self_ref: bool,
    return_bool: bool,
    add_never_return: bool,
    emit_fail: bool,
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    if methods.is_empty() {
        if emit_fail {
            emit_router_dispatch_fail(code, contract_name, return_bool, indent);
        }
        return;
    }
    let var_name = match selector {
        DispatchSelector::Var(v) => v.to_string(),
        DispatchSelector::AppArg => {
            code.push_str(&format!(
                "{indent}let __puya_selector = puya_sdk::tx::app_arg(0);\n"
            ));
            "__puya_selector".to_string()
        }
    };
    if methods.len() == 1 && !return_bool && emit_fail {
        let m = methods[0];
        let sel_expr = emit_selector_expr(contract_name, m);
        emit_selector_comment(code, indent, m);
        code.push_str(&format!("{indent}if {var_name} == {sel_expr} {{\n"));
        let inner_indent = format!("{indent}    ");
        emit_abi_method_body(
            code,
            contract_name,
            m,
            false,
            use_self_ref,
            return_bool,
            &inner_indent,
        );
        emit_never_return(code, m, return_bool, add_never_return, &inner_indent);
        code.push_str(&format!("{indent}}}\n"));
        emit_standard_trait_fallback(code, contract_name, indent);
        return;
    }
    let inner_indent = format!("{indent}    ");
    for m in methods {
        let sel_expr = emit_selector_expr(contract_name, m);
        emit_selector_comment(code, indent, m);
        code.push_str(&format!("{indent}if {var_name} == {sel_expr} {{\n"));
        emit_abi_method_body(
            code,
            contract_name,
            m,
            false,
            use_self_ref,
            return_bool,
            &inner_indent,
        );
        emit_never_return(code, m, return_bool, add_never_return, &inner_indent);
        code.push_str(&format!("{indent}}}\n"));
    }
    if emit_fail {
        emit_router_dispatch_fail(code, contract_name, return_bool, indent);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_oc_group_dispatch(
    code: &mut String,
    contract_name: &str,
    methods: &[&AbiMethodSpec],
    use_self_ref: bool,
    return_bool: bool,
    add_never_return: bool,
    emit_fail: bool,
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    let allow: Vec<&AbiMethodSpec> = methods
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Allow)
        .collect();
    let require: Vec<&AbiMethodSpec> = methods
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Require)
        .collect();
    let disallow: Vec<&AbiMethodSpec> = methods
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Disallow)
        .collect();

    let only_allow = require.is_empty() && disallow.is_empty();
    if !allow.is_empty() {
        emit_bucket_dispatch(
            code,
            contract_name,
            &allow,
            use_self_ref,
            return_bool,
            add_never_return,
            only_allow && emit_fail,
            indent,
            selector,
        );
    }

    match (require.is_empty(), disallow.is_empty()) {
        (false, false) => {
            code.push_str(&format!(
                "{indent}if puya_sdk::tx::application_id() == 0 {{\n"
            ));
            let inner_indent = format!("{indent}    ");
            emit_bucket_dispatch(
                code,
                contract_name,
                &require,
                use_self_ref,
                return_bool,
                add_never_return,
                emit_fail,
                &inner_indent,
                selector,
            );
            if emit_fail {
                code.push_str(&format!("{indent}}}\n"));
                emit_bucket_dispatch(
                    code,
                    contract_name,
                    &disallow,
                    use_self_ref,
                    return_bool,
                    add_never_return,
                    true,
                    indent,
                    selector,
                );
            } else {
                code.push_str(&format!("{indent}}} else {{\n"));
                emit_bucket_dispatch(
                    code,
                    contract_name,
                    &disallow,
                    use_self_ref,
                    return_bool,
                    add_never_return,
                    false,
                    &inner_indent,
                    selector,
                );
                code.push_str(&format!("{indent}}}\n"));
            }
        }
        (false, true) => {
            if return_bool {
                code.push_str(&format!(
                    "{indent}if puya_sdk::tx::application_id() != 0 {{ return false; }}\n"
                ));
            } else {
                code.push_str(&format!(
                    "{indent}puya_sdk::assert(puya_sdk::tx::application_id() == 0);\n"
                ));
            }
            emit_bucket_dispatch(
                code,
                contract_name,
                &require,
                use_self_ref,
                return_bool,
                add_never_return,
                emit_fail,
                indent,
                selector,
            );
        }
        (true, false) => {
            if return_bool {
                code.push_str(&format!(
                    "{indent}if puya_sdk::tx::application_id() == 0 {{ return false; }}\n"
                ));
            } else {
                code.push_str(&format!(
                    "{indent}puya_sdk::assert(puya_sdk::tx::application_id() != 0);\n"
                ));
            }
            emit_bucket_dispatch(
                code,
                contract_name,
                &disallow,
                use_self_ref,
                return_bool,
                add_never_return,
                emit_fail,
                indent,
                selector,
            );
        }
        (true, true) => {
            if allow.is_empty() && emit_fail {
                emit_router_dispatch_fail(code, contract_name, return_bool, indent);
            }
        }
    }
}

fn emit_special_oc_group_route(
    code: &mut String,
    contract_name: &str,
    group: &OcMethodGroup<'_>,
    use_self_ref: bool,
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    let lhs = match selector {
        DispatchSelector::AppArg => "puya_sdk::tx::app_arg(0)".to_string(),
        DispatchSelector::Var(v) => v.to_string(),
    };
    for m in &group.methods {
        let sel_expr = emit_selector_expr(contract_name, m);
        emit_selector_comment(code, indent, m);
        code.push_str(&format!("{indent}if {lhs} == {sel_expr} {{\n"));
        let inner_indent = format!("{indent}    ");
        emit_single_method_route_inner(
            code,
            contract_name,
            m,
            use_self_ref,
            false,
            false,
            &inner_indent,
        );
        code.push_str(&format!("{indent}}}\n"));
    }
}

/// Emits grouped ARC-4 ABI selector dispatch for non-bool standard contract routers.
///
/// Methods are grouped by allowed `OnCompletion` actions. Non-default OC groups are routed
/// explicitly by selector before the shared default `NoOp` guard. The default group's
/// explicit methods dispatch only when the default OC matches, then trait dispatch runs
/// once before the default OC assertion/abort so trait-contributed non-default
/// `OnCompletion` routes are reachable while explicit default overrides still win.
#[allow(clippy::too_many_arguments)]
fn emit_generic_default_abi_dispatch_rest(
    code: &mut String,
    contract_name: &str,
    default_group: Option<&OcMethodGroup<'_>>,
    use_self_ref: bool,
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    let Some(default_group) = default_group else {
        emit_standard_trait_dispatch_check(code, contract_name, indent);
        code.push_str(&format!("{indent}puya_sdk::abort();\n"));
        return;
    };
    // Keep explicit default (NoOp) selector dispatch ahead of trait dispatch for default
    // calls so explicit overrides win, but let trait-contributed non-default `OnCompletion`
    // routes run before the fallback trap. The final miss path always aborts; the former
    // trailing default-OC assertion only distinguished two already-trapping paths and
    // forced the completion value (and its dup/bury spill) to stay live across dispatch.
    let default_oc_cond = generate_oc_condition_with_expr(
        "puya_sdk::tx::on_completion()",
        &default_group.on_completions,
    );
    code.push_str(&format!("{indent}if {default_oc_cond} {{\n"));
    let inner_indent = format!("{indent}    ");
    emit_oc_group_dispatch(
        code,
        contract_name,
        &default_group.methods,
        use_self_ref,
        false,
        false,
        false,
        &inner_indent,
        selector,
    );
    code.push_str(&format!("{indent}}}\n"));
    emit_standard_trait_dispatch_check(code, contract_name, indent);
    code.push_str(&format!("{indent}puya_sdk::abort();\n"));
}

/// Fast default-group dispatch when all implemented contract traits are default-`NoOp` and
/// default-`Disallow`: the caller has already asserted `OnCompletion == NoOp`, and the
/// guardless checked trait dispatcher is only reachable when `ApplicationID != 0`.
#[allow(clippy::too_many_arguments)]
fn emit_fast_trait_ready_dispatch_rest(
    code: &mut String,
    contract_name: &str,
    default_group: Option<&OcMethodGroup<'_>>,
    use_self_ref: bool,
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    let Some(default_group) = default_group else {
        code.push_str(&format!(
            "{indent}if puya_sdk::tx::application_id() != 0 {{\n"
        ));
        let inner_indent = format!("{indent}    ");
        emit_checked_trait_dispatch_check(code, contract_name, &inner_indent);
        code.push_str(&format!("{indent}}}\n"));
        code.push_str(&format!("{indent}puya_sdk::abort();\n"));
        return;
    };
    let allow: Vec<&AbiMethodSpec> = default_group
        .methods
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Allow)
        .collect();
    let require: Vec<&AbiMethodSpec> = default_group
        .methods
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Require)
        .collect();
    let disallow: Vec<&AbiMethodSpec> = default_group
        .methods
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Disallow)
        .collect();

    if !allow.is_empty() {
        emit_bucket_dispatch(
            code,
            contract_name,
            &allow,
            use_self_ref,
            false,
            false,
            false,
            indent,
            selector,
        );
    }

    match (require.is_empty(), disallow.is_empty()) {
        (false, false) => {
            code.push_str(&format!(
                "{indent}if puya_sdk::tx::application_id() == 0 {{\n"
            ));
            let inner_indent = format!("{indent}    ");
            emit_bucket_dispatch(
                code,
                contract_name,
                &require,
                use_self_ref,
                false,
                false,
                false,
                &inner_indent,
                selector,
            );
            code.push_str(&format!("{inner_indent}puya_sdk::abort();\n"));
            code.push_str(&format!("{indent}}} else {{\n"));
            emit_bucket_dispatch(
                code,
                contract_name,
                &disallow,
                use_self_ref,
                false,
                false,
                false,
                &inner_indent,
                selector,
            );
            emit_checked_trait_dispatch_check(code, contract_name, &inner_indent);
            code.push_str(&format!("{inner_indent}puya_sdk::abort();\n"));
            code.push_str(&format!("{indent}}}\n"));
        }
        (false, true) => {
            code.push_str(&format!(
                "{indent}puya_sdk::assert(puya_sdk::tx::application_id() == 0);\n"
            ));
            emit_bucket_dispatch(
                code,
                contract_name,
                &require,
                use_self_ref,
                false,
                false,
                false,
                indent,
                selector,
            );
            code.push_str(&format!("{indent}puya_sdk::abort();\n"));
        }
        (true, false) => {
            code.push_str(&format!(
                "{indent}puya_sdk::assert(puya_sdk::tx::application_id() != 0);\n"
            ));
            emit_bucket_dispatch(
                code,
                contract_name,
                &disallow,
                use_self_ref,
                false,
                false,
                false,
                indent,
                selector,
            );
            emit_checked_trait_dispatch_check(code, contract_name, indent);
            code.push_str(&format!("{indent}puya_sdk::abort();\n"));
        }
        (true, true) => {
            // Only default-`Allow` methods (if any) exist in the default group.
            code.push_str(&format!(
                "{indent}if puya_sdk::tx::application_id() != 0 {{\n"
            ));
            let inner_indent = format!("{indent}    ");
            emit_checked_trait_dispatch_check(code, contract_name, &inner_indent);
            code.push_str(&format!("{indent}}}\n"));
            code.push_str(&format!("{indent}puya_sdk::abort();\n"));
        }
    }
}

/// Fast default-group dispatch when all traits are default-`NoOp`, keeping the existing
/// guarded trait dispatcher for create-mode checks when the traits are not all
/// default-`Disallow` (or when there are no trait methods).
#[allow(clippy::too_many_arguments)]
fn emit_fast_oc_only_dispatch_rest(
    code: &mut String,
    contract_name: &str,
    default_group: Option<&OcMethodGroup<'_>>,
    use_self_ref: bool,
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    if let Some(default_group) = default_group {
        emit_oc_group_dispatch(
            code,
            contract_name,
            &default_group.methods,
            use_self_ref,
            false,
            false,
            false,
            indent,
            selector,
        );
    }
    emit_standard_trait_dispatch_check(code, contract_name, indent);
    code.push_str(&format!("{indent}puya_sdk::abort();\n"));
}

#[allow(clippy::too_many_arguments)]
fn emit_fast_oc_asserted_dispatch_rest(
    code: &mut String,
    contract_name: &str,
    default_group: Option<&OcMethodGroup<'_>>,
    use_self_ref: bool,
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    // All trait ABI methods are default-NoOp only: assert once up front like the reference
    // router, then branch on whether every trait method is also default-Disallow so the
    // guardless checked trait dispatcher can be used only after ApplicationID != 0 is known.
    code.push_str(&format!(
        "{indent}puya_sdk::assert(puya_sdk::tx::on_completion() == puya_sdk::OnCompletion::NoOp as u64);\n"
    ));
    let all_disallow = format!(
        "puya_sdk::intrinsics::__puya_contract_traits_all_default_disallow::<{contract_name}>()"
    );
    code.push_str(&format!("{indent}if {all_disallow} {{\n"));
    let inner_indent = format!("{indent}    ");
    emit_fast_trait_ready_dispatch_rest(
        code,
        contract_name,
        default_group,
        use_self_ref,
        &inner_indent,
        selector,
    );
    code.push_str(&format!("{indent}}} else {{\n"));
    emit_fast_oc_only_dispatch_rest(
        code,
        contract_name,
        default_group,
        use_self_ref,
        &inner_indent,
        selector,
    );
    code.push_str(&format!("{indent}}}\n"));
}

/// Emits grouped ARC-4 ABI selector dispatch for non-bool standard contract routers.
///
/// Explicit non-default `OnCompletion` method groups route by selector first. The remaining
/// default-`NoOp` dispatch branches on compile-time contract-trait metadata: when no trait
/// contributes a non-default completion action the reference-style single `OnCompletion`
/// assertion is used, and when all trait methods are default-`Disallow` the trait fallback
/// uses the guardless checked dispatcher only after `ApplicationID != 0`. Otherwise the
/// generic wrapper keeps trait non-default `OnCompletion` routes reachable (RC-002).
#[allow(clippy::too_many_arguments)]
fn emit_grouped_abi_dispatch(
    code: &mut String,
    contract_name: &str,
    methods: &[&AbiMethodSpec],
    use_self_ref: bool,
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    if methods.is_empty() {
        code.push_str(&format!("{indent}puya_sdk::abort();\n"));
        return;
    }

    let groups = group_abi_methods_by_oc(methods);
    let default_idx = groups
        .iter()
        .position(|group| is_default_noop_oc(&group.on_completions));

    for (idx, group) in groups.iter().enumerate() {
        if Some(idx) == default_idx {
            continue;
        }
        emit_special_oc_group_route(
            code,
            contract_name,
            group,
            use_self_ref,
            indent,
            selector,
        );
    }

    let default_group = default_idx.map(|idx| &groups[idx]);
    let have_non_default_oc = format!(
        "puya_sdk::intrinsics::__puya_contract_traits_have_non_default_oc::<{contract_name}>()"
    );
    code.push_str(&format!("{indent}if !({have_non_default_oc}) {{\n"));
    let inner_indent = format!("{indent}    ");
    emit_fast_oc_asserted_dispatch_rest(
        code,
        contract_name,
        default_group,
        use_self_ref,
        &inner_indent,
        selector,
    );
    code.push_str(&format!("{indent}}} else {{\n"));
    emit_generic_default_abi_dispatch_rest(
        code,
        contract_name,
        default_group,
        use_self_ref,
        &inner_indent,
        selector,
    );
    code.push_str(&format!("{indent}}}\n"));
}

/// Emits grouped dispatch for a contract trait's default dispatcher.
///
/// Unlike the safe bool-returning contract router, trait dispatch hoists the shared
/// default OC check unconditionally and splits create/call selector dispatch once, matching
/// the reference router shape. Non-default OC groups are routed explicitly by selector
/// before the default guard.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_interface_abi_dispatch(
    code: &mut String,
    contract_name: &str,
    methods: &[&AbiMethodSpec],
    indent: &str,
    selector: DispatchSelector<'_>,
) {
    if methods.is_empty() {
        code.push_str(&format!("{indent}return false;\n"));
        return;
    }
    let groups = group_abi_methods_by_oc(methods);
    let default_idx = groups
        .iter()
        .position(|group| is_default_noop_oc(&group.on_completions));

    let lhs = match selector {
        DispatchSelector::AppArg => "puya_sdk::tx::app_arg(0)".to_string(),
        DispatchSelector::Var(v) => v.to_string(),
    };

    for (idx, group) in groups.iter().enumerate() {
        if Some(idx) == default_idx {
            continue;
        }
        for m in &group.methods {
            let sel_expr = emit_selector_expr(contract_name, m);
            emit_selector_comment(code, indent, m);
            code.push_str(&format!("{indent}if {lhs} == {sel_expr} {{\n"));
            let inner_indent = format!("{indent}    ");
            emit_single_method_route_inner(
                code,
                contract_name,
                m,
                true,
                true,
                true,
                &inner_indent,
            );
            code.push_str(&format!("{indent}}}\n"));
        }
    }

    let Some(default_idx) = default_idx else {
        code.push_str(&format!("{indent}return false;\n"));
        return;
    };
    let default_group = &groups[default_idx];
    let oc_cond = generate_oc_condition_with_expr(
        "puya_sdk::tx::on_completion()",
        &default_group.on_completions,
    );
    code.push_str(&format!("{indent}if {oc_cond} {{\n"));
    let inner_indent = format!("{indent}    ");
    emit_oc_group_dispatch(
        code,
        contract_name,
        &default_group.methods,
        true,
        true,
        true,
        true,
        &inner_indent,
        selector,
    );
    code.push_str(&format!("{indent}}}\n"));
    code.push_str(&format!("{indent}return false;\n"));
}

fn emit_bool_dispatch_group(
    code: &mut String,
    contract_name: &str,
    methods: &[&AbiMethodSpec],
    use_self_ref: bool,
    indent: &str,
) {
    if methods.is_empty() {
        emit_bool_trait_fallback(code, contract_name, indent);
        return;
    }
    code.push_str(&format!(
        "{indent}let __puya_selector = puya_sdk::tx::app_arg(0);\n"
    ));
    let inner_indent = format!("{indent}    ");
    for m in methods {
        let sel_expr = emit_selector_expr(contract_name, m);
        emit_selector_comment(code, indent, m);
        code.push_str(&format!("{indent}if __puya_selector == {sel_expr} {{\n"));
        emit_abi_method_body(
            code,
            contract_name,
            m,
            true,
            use_self_ref,
            true,
            &inner_indent,
        );
        code.push_str(&format!("{indent}}}\n"));
    }
    emit_bool_trait_fallback(code, contract_name, indent);
}

/// Safe per-method dispatch for bool-returning custom-approval routers.
///
/// Each matched selector checks create mode before the OC assertion so a selector miss or
/// create-mode mismatch returns `false` (allowing `approval_program()` fallback), while a
/// matched method with a valid create mode and wrong OC still traps via `assert`.
fn emit_bool_abi_router_dispatch(
    code: &mut String,
    contract_name: &str,
    abi_methods: &[AbiMethodSpec],
    use_self_ref: bool,
) {
    let abi_refs: Vec<&AbiMethodSpec> = abi_methods.iter().collect();
    let allow_abis: Vec<&AbiMethodSpec> = abi_refs
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Allow)
        .collect();
    let create_abis: Vec<&AbiMethodSpec> = abi_refs
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Require)
        .collect();
    let call_abis: Vec<&AbiMethodSpec> = abi_refs
        .iter()
        .copied()
        .filter(|m| m.create_mode == CreateMode::Disallow)
        .collect();

    if !allow_abis.is_empty() {
        let need_more = !create_abis.is_empty() || !call_abis.is_empty();
        if !need_more {
            emit_bool_dispatch_group(code, contract_name, &allow_abis, use_self_ref, "    ");
            return;
        }
        code.push_str("    let __puya_allow_sel = puya_sdk::tx::app_arg(0);\n");
        for m in &allow_abis {
            let sel_expr = emit_selector_expr(contract_name, m);
            emit_selector_comment(code, "    ", m);
            code.push_str(&format!("    if __puya_allow_sel == {sel_expr} {{\n"));
            emit_abi_method_body(
                code,
                contract_name,
                m,
                true,
                use_self_ref,
                true,
                "        ",
            );
            code.push_str("    }\n");
        }
    }

    match (create_abis.is_empty(), call_abis.is_empty()) {
        (true, false) => {
            code.push_str("    if puya_sdk::tx::application_id() == 0 {\n");
            emit_bool_trait_fallback(code, contract_name, "        ");
            code.push_str("    }\n");
            emit_bool_dispatch_group(code, contract_name, &call_abis, use_self_ref, "    ");
        }
        (false, true) => {
            code.push_str("    if puya_sdk::tx::application_id() != 0 {\n");
            emit_bool_trait_fallback(code, contract_name, "        ");
            code.push_str("    }\n");
            emit_bool_dispatch_group(code, contract_name, &create_abis, use_self_ref, "    ");
        }
        (false, false) => {
            code.push_str("    if puya_sdk::tx::application_id() == 0 {\n");
            emit_bool_dispatch_group(
                code,
                contract_name,
                &create_abis,
                use_self_ref,
                "        ",
            );
            code.push_str("    }\n");
            emit_bool_dispatch_group(code, contract_name, &call_abis, use_self_ref, "    ");
        }
        (true, true) => {
            if allow_abis.is_empty() {
                emit_bool_trait_fallback(code, contract_name, "    ");
            }
        }
    }
}

fn emit_router_body(
    code: &mut String,
    contract_name: &str,
    abi_methods: &[AbiMethodSpec],
    bare_methods: &[BareMethodSpec],
    use_self_ref: bool,
    return_bool: bool,
) {
    let approval_bares: Vec<&BareMethodSpec> = bare_methods.iter().filter(|b| !b.clear).collect();
    let has_create_abi = abi_methods
        .iter()
        .any(|m| matches!(m.create_mode, CreateMode::Require | CreateMode::Allow));
    let has_default_bare_create = approval_bares.is_empty() && !has_create_abi;
    let has_any_bare = !approval_bares.is_empty() || has_default_bare_create;
    let ret_ok = if return_bool { "true" } else { "1" };
    let fail_stmt = if return_bool {
        "return false;"
    } else {
        "puya_sdk::abort();"
    };

    if has_any_bare {
        code.push_str("    if puya_sdk::tx::num_app_args() == 0 {\n");
        if has_default_bare_create {
            let have_create = format!(
                "puya_sdk::intrinsics::__puya_contract_traits_have_create::<{contract_name}>()"
            );
            if return_bool {
                code.push_str(&format!(
                    "        if !({have_create}) {{\n            return (puya_sdk::tx::on_completion() == puya_sdk::OnCompletion::NoOp as u64) & (puya_sdk::tx::application_id() == 0);\n        }}\n"
                ));
                code.push_str("        return false;\n");
            } else {
                code.push_str(&format!(
                    "        if !({have_create}) {{\n            return ((puya_sdk::tx::on_completion() == puya_sdk::OnCompletion::NoOp as u64) & (puya_sdk::tx::application_id() == 0)) as u64;\n        }}\n"
                ));
                code.push_str("        puya_sdk::abort();\n");
            }
        } else if approval_bares.len() == 1 && !return_bool {
            let bare = approval_bares[0];
            match bare.create_mode {
                CreateMode::Require => {
                    code.push_str("        puya_sdk::assert(puya_sdk::tx::application_id() == 0);\n");
                }
                CreateMode::Disallow => {
                    code.push_str("        puya_sdk::assert(puya_sdk::tx::application_id() != 0);\n");
                }
                CreateMode::Allow => {}
            }
            let oc_cond = generate_oc_condition_with_expr(
                "puya_sdk::tx::on_completion()",
                &bare.on_completions,
            );
            code.push_str(&format!("        puya_sdk::assert({oc_cond});\n"));
            if use_self_ref {
                code.push_str(&format!("        self.{}();\n        return {ret_ok};\n", bare.rust_name));
            } else {
                code.push_str(&format!(
                    "        #[allow(unused_mut)]\n        let mut __puya_self = {contract_name}::__puya_init();\n        __puya_self.{}();\n        return {ret_ok};\n",
                    bare.rust_name
                ));
            }
        } else {
            code.push_str("        let __puya_is_create = puya_sdk::tx::application_id() == 0;\n");
            code.push_str("        let __puya_oc = puya_sdk::tx::on_completion();\n");
            for bare in &approval_bares {
                let oc_cond = generate_oc_condition_with_expr("__puya_oc", &bare.on_completions);
                let full_cond = match bare.create_mode {
                    CreateMode::Require => format!("__puya_is_create && ({oc_cond})"),
                    CreateMode::Disallow => format!("!__puya_is_create && ({oc_cond})"),
                    CreateMode::Allow => oc_cond,
                };
                if use_self_ref {
                    code.push_str(&format!(
                        "        if {full_cond} {{\n            self.{}();\n            return {ret_ok};\n        }}\n",
                        bare.rust_name
                    ));
                } else {
                    code.push_str(&format!(
                        "        if {full_cond} {{\n            #[allow(unused_mut)]\n            let mut __puya_self = {contract_name}::__puya_init();\n            __puya_self.{}();\n            return {ret_ok};\n        }}\n",
                        bare.rust_name
                    ));
                }
            }
            code.push_str(&format!("        {fail_stmt}\n"));
        }
        code.push_str("    }\n");
    }

    if abi_methods.is_empty() {
        if return_bool {
            code.push_str(&format!(
                "    return puya_sdk::intrinsics::__puya_contract_traits_dispatch::<{contract_name}>(self, puya_sdk::tx::app_arg(0));\n"
            ));
        } else {
            emit_standard_trait_fallback(code, contract_name, "    ");
        }
        return;
    }

    if return_bool {
        emit_bool_abi_router_dispatch(code, contract_name, abi_methods, use_self_ref);
    } else {
        let abi_refs: Vec<&AbiMethodSpec> = abi_methods.iter().collect();
        emit_grouped_abi_dispatch(
            code,
            contract_name,
            &abi_refs,
            use_self_ref,
            "    ",
            DispatchSelector::AppArg,
        );
    }
}

/// Emits the approval/clear router for a contract. Explicit `#[method]` impl methods use the
/// grouped selector dispatch; selector misses fall back to contract-trait dispatch resolved by
/// the backend through `__puya_contract_traits_dispatch::<Contract>`.
fn generate_router(
    contract_name: &str,
    abi_methods: &[AbiMethodSpec],
    bare_methods: &[BareMethodSpec],
    init_method: Option<&str>,
    custom_approval: Option<bool>,
) -> String {
    let mut code = String::new();

    if let Some(returns_bool) = custom_approval {
        // Expose `__puya_abi_router(&mut self) -> bool` for `approval_program()` to delegate to.
        code.push_str(&format!(
            r#"
impl {contract_name} {{
    #[allow(dead_code, unused_mut)]
    pub fn __puya_abi_router(&mut self) -> bool {{
"#
        ));
        emit_router_body(&mut code, contract_name, abi_methods, bare_methods, true, true);
        code.push_str("    }\n}\n");

        code.push_str(
            r#"
#[unsafe(export_name = "__puya_approval")]
pub fn __puya_contract_approval() -> u64 {
"#,
        );
        code.push_str(&format!(
            "    #[allow(unused_mut)]\n    let mut __puya_self = {contract_name}::__puya_init();\n"
        ));
        if let Some(init_fn) = init_method {
            code.push_str(&format!(
                "    if puya_sdk::tx::application_id() == 0 {{\n        __puya_self.{init_fn}();\n    }}\n"
            ));
        }
        if returns_bool {
            code.push_str("    __puya_self.approval_program() as u64\n}\n");
        } else {
            code.push_str("    __puya_self.approval_program()\n}\n");
        }
    } else {
        // --- Standard ARC-4 Approval program router ---
        code.push_str(
            r#"
#[unsafe(export_name = "__puya_approval")]
pub fn __puya_contract_approval() -> u64 {
"#,
        );
        if let Some(init_fn) = init_method {
            code.push_str(&format!(
                "    if puya_sdk::tx::application_id() == 0 {{\n        #[allow(unused_mut)]\n        let mut __puya_init_self = {contract_name}::__puya_init();\n        __puya_init_self.{init_fn}();\n    }}\n"
            ));
        }
        emit_router_body(&mut code, contract_name, abi_methods, bare_methods, false, false);
        code.push_str("}\n");
    }

    // --- Clear-state program ---
    let clear_bare = bare_methods.iter().find(|b| b.clear);
    if let Some(cb) = clear_bare {
        code.push_str(&format!(
            r#"
#[unsafe(export_name = "__puya_clear")]
pub fn __puya_contract_clear() -> u64 {{
    #[allow(unused_mut)]
    let mut __puya_self = {contract_name}::__puya_init();
    __puya_self.{}();
    1
}}
"#,
            cb.rust_name
        ));
    } else {
        code.push_str(
            r#"
#[unsafe(export_name = "__puya_clear")]
pub fn __puya_contract_clear() -> u64 {
    1
}
"#,
        );
    }

    code
}

/// Expands `#[puya_macros::intrinsic("name")]` into `#[inline(never)] #[doc(alias = "__puya_intrinsic:<name>")]`.
pub fn expand_intrinsic(attr: TokenStream, item: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = attr.into_iter().collect();
    let Some(name) = tokens.first().and_then(parse_string_lit) else {
        return compile_err("#[puya_macros::intrinsic(\"...\")] requires a string literal intrinsic name");
    };
    let mut out: TokenStream = format!(
        "#[inline(never)]\n#[doc(alias = \"__puya_intrinsic:{name}\")]\n"
    )
    .parse()
    .expect("valid intrinsic attr");
    out.extend(item);
    out
}

/// Validates a comma-separated `scratch_slots` reservation spec (e.g. `"0"`, `"1, 2, 3..20"`,
/// `"200..256"`, `"50..53:2"`, or `""`) ensuring all reserved slot indices fit in `0..=255`.
fn validate_scratch_slots_spec(spec: &str) -> Result<(), String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    for part in trimmed.split(',') {
        let item = part.trim();
        if item.is_empty() {
            continue;
        }
        // Optional `:step` suffix on ranges (e.g. `50..53:2`).
        let (range_part, step_part) = match item.split_once(':') {
            Some((r, s)) => (r.trim(), Some(s.trim())),
            None => (item, None),
        };
        if let Some(step_s) = step_part {
            let step: i64 = step_s.parse().map_err(|_| {
                format!("invalid scratch_slots step `{step_s}` in `{spec}`")
            })?;
            if step == 0 {
                return Err(format!("scratch_slots range step cannot be 0 in `{spec}`"));
            }
        }
        if let Some((start_s, end_s)) = range_part.split_once("..=") {
            let start: u64 = start_s.trim().parse().map_err(|_| {
                format!("invalid scratch_slots range start `{start_s}` in `{spec}`")
            })?;
            let end: u64 = end_s.trim().parse().map_err(|_| {
                format!("invalid scratch_slots range end `{end_s}` in `{spec}`")
            })?;
            if start > 255 || end > 255 {
                return Err(format!(
                    "scratch_slots index out of range 0..=255 in `{item}`"
                ));
            }
        } else if let Some((start_s, end_s)) = range_part.split_once("..") {
            let start: u64 = start_s.trim().parse().map_err(|_| {
                format!("invalid scratch_slots range start `{start_s}` in `{spec}`")
            })?;
            let end: u64 = end_s.trim().parse().map_err(|_| {
                format!("invalid scratch_slots range end `{end_s}` in `{spec}`")
            })?;
            if start > 255 || end > 256 {
                return Err(format!(
                    "scratch_slots range `{item}` exceeds valid AVM scratch slot indices 0..=255"
                ));
            }
        } else {
            let slot: u64 = range_part.parse().map_err(|_| {
                format!("invalid scratch_slots entry `{range_part}` in `{spec}`")
            })?;
            if slot > 255 {
                return Err(format!(
                    "scratch_slots index {slot} exceeds maximum AVM scratch slot 255"
                ));
            }
        }
    }
    Ok(())
}

fn format_logged_error_payload(chunks: &[Vec<TokenTree>]) -> Result<String, TokenStream> {
    if chunks.is_empty() {
        return Err(compile_err(
            "logged error requires at least an error code string literal",
        ));
    }
    let Some(code) = chunks[0].first().and_then(parse_string_lit) else {
        return Err(compile_err(
            "logged error code must be a string literal",
        ));
    };
    if code.is_empty() {
        return Err(compile_err("logged error code cannot be empty"));
    }
    if code.contains(':') {
        return Err(compile_err(
            "logged error code cannot contain ':' (ARC-65 delimiter)",
        ));
    }

    let mut message: Option<String> = None;
    let mut prefix = "ERR".to_string();

    for chunk in &chunks[1..] {
        if chunk.len() >= 3
            && let TokenTree::Ident(key) = &chunk[0]
            && matches!(&chunk[1], TokenTree::Punct(p) if p.as_char() == '=')
        {
            let key_str = key.to_string();
            let Some(val) = chunk.get(2).and_then(parse_string_lit) else {
                return Err(compile_err(&format!(
                    "logged error `{key_str}` argument must be a string literal"
                )));
            };
            match key_str.as_str() {
                "message" | "error_message" => message = Some(val),
                "prefix" => prefix = val,
                "desc" => {
                    // Human-readable source description (accepted for Puya/ARC-56 parity).
                }
                other => {
                    return Err(compile_err(&format!(
                        "unknown logged error option `{other}` (expected `message`, `prefix`, or `desc`)"
                    )));
                }
            }
        } else if chunk.len() == 1
            && let Some(val) = parse_string_lit(&chunk[0])
        {
            if message.is_none() {
                message = Some(val);
            } else {
                return Err(compile_err("unexpected extra positional string in logged error"));
            }
        } else {
            return Err(compile_err("invalid argument in logged error macro"));
        }
    }

    if prefix != "ERR" && prefix != "AER" {
        return Err(compile_err(
            "logged error prefix must be \"ERR\" or \"AER\"",
        ));
    }
    if let Some(ref msg) = message
        && msg.contains(':')
    {
        return Err(compile_err(
            "logged error message cannot contain ':' (ARC-65 delimiter)",
        ));
    }

    Ok(match message {
        Some(msg) if !msg.is_empty() => format!("{prefix}:{code}:{msg}"),
        _ => format!("{prefix}:{code}"),
    })
}

fn escape_rust_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn split_expr_commas(tokens: &[TokenTree]) -> Vec<Vec<TokenTree>> {
    let mut parts = Vec::new();
    let mut current = Vec::new();
    for tt in tokens {
        if matches!(tt, TokenTree::Punct(p) if p.as_char() == ',') {
            if !current.is_empty() {
                parts.push(std::mem::take(&mut current));
            }
        } else {
            current.push(tt.clone());
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

pub fn expand_logged_assert(input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let chunks = split_expr_commas(&tokens);
    if chunks.len() < 2 {
        return compile_err("logged_assert! requires `(cond, \"code\" [, \"message\"][, prefix = \"...\"][, desc = \"...\"])`");
    }
    let cond_src = tokens_to_string(&chunks[0]);
    let payload = match format_logged_error_payload(&chunks[1..]) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let escaped = escape_rust_str(&payload);
    format!(
        "{{ if !({cond_src}) {{ puya_sdk::log(puya_sdk::Bytes::from_str(\"{escaped}\")); puya_sdk::abort(); }} }}"
    )
    .parse()
    .expect("valid logged_assert expansion")
}

pub fn expand_match_arc65_error(input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let chunks = split_expr_commas(&tokens);
    if chunks.len() < 2 {
        return compile_err(
            "match_arc65_error! requires `(error, PATTERN => ACTION, ..., _ => DEFAULT [, ok => ACTION])`",
        );
    }
    let error_src = tokens_to_string(&chunks[0]);
    let mut cases: Vec<(String, String)> = Vec::new();
    let mut default: Option<String> = None;
    let mut ok: Option<String> = None;
    for chunk in &chunks[1..] {
        let arrow_pos = chunk.windows(2).position(|w| {
            matches!(&w[0], TokenTree::Punct(p) if p.as_char() == '=')
                && matches!(&w[1], TokenTree::Punct(p) if p.as_char() == '>')
        });
        let Some(arrow_pos) = arrow_pos else {
            return compile_err("match_arc65_error! arm must use `PATTERN => ACTION`");
        };
        let lhs_src = tokens_to_string(&chunk[..arrow_pos]);
        let lhs = lhs_src.trim();
        let rhs = tokens_to_string(&chunk[arrow_pos + 2..]);
        if lhs == "_" || lhs == "default" {
            if default.is_some() {
                return compile_err("match_arc65_error! has more than one `_`/default arm");
            }
            default = Some(rhs);
        } else if lhs == "ok" {
            if ok.is_some() {
                return compile_err("match_arc65_error! has more than one `ok` arm");
            }
            ok = Some(rhs);
        } else {
            cases.push((lhs_src, rhs));
        }
    }
    let Some(default) = default else {
        return compile_err("match_arc65_error! requires an explicit `_ => ...` default arm");
    };
    let ok_src = ok.unwrap_or_else(|| "()".to_string());
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("    let __arc65_error = {error_src};\n"));
    out.push_str("    if puya_sdk::arc4::is_arc65_error(__arc65_error) {\n");
    out.push_str("        let __arc65_tail = puya_sdk::arc4::arc65_error_tail(__arc65_error).as_bytes();\n");
    for (pattern, action) in &cases {
        out.push_str(&format!(
            "        if __arc65_tail == puya_sdk::Bytes::from_slice(({pattern}).as_bytes()) {{ {action} }} else "
        ));
    }
    out.push_str(&format!("        {{ {default} }}\n"));
    out.push_str("    } else {\n");
    out.push_str(&format!("        {ok_src}\n"));
    out.push_str("    }\n");
    out.push('}');
    out.parse().expect("valid match_arc65_error expansion")
}

pub fn expand_logged_err(input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let chunks = split_expr_commas(&tokens);
    let payload = match format_logged_error_payload(&chunks) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let escaped = escape_rust_str(&payload);
    format!(
        "{{ puya_sdk::log(puya_sdk::Bytes::from_str(\"{escaped}\")); puya_sdk::abort(); }}"
    )
    .parse()
    .expect("valid logged_err expansion")
}

/// Expands `#[puya_macros::logicsig(...)]` on a standalone LogicSig function.
pub fn expand_logicsig(attr: TokenStream, item: TokenStream) -> TokenStream {
    let attr_tokens: Vec<TokenTree> = attr.into_iter().collect();
    let mut avm_version: Option<u32> = None;
    let mut autosalt: Option<bool> = None;
    let mut validate_encoding = true;

    for (k, v) in parse_attr_items(&attr_tokens) {
        match (k.as_str(), v) {
            ("name", AttrVal::Str(_)) => {}
            ("avm_version", AttrVal::Str(s)) => match s.parse::<u32>() {
                Ok(ver) if (10..=13).contains(&ver) => avm_version = Some(ver),
                _ => {
                    return compile_err(&format!(
                        "invalid avm_version `{s}` in #[logicsig] (expected 10..=13)"
                    ));
                }
            },
            ("autosalt", AttrVal::Str(s)) => match s.as_str() {
                "true" => autosalt = Some(true),
                "false" => autosalt = Some(false),
                _ => {
                    return compile_err(&format!(
                        "invalid autosalt `{s}` in #[logicsig] (expected true or false)"
                    ));
                }
            },
            ("autosalt", AttrVal::Flag) => autosalt = Some(true),
            ("validate_encoding", AttrVal::Str(s)) => match s.as_str() {
                "args" => validate_encoding = true,
                "unsafe_disabled" => validate_encoding = false,
                _ => {
                    return compile_err(&format!(
                        "invalid validate_encoding `{s}` in #[logicsig] (expected \"args\" or \"unsafe_disabled\")"
                    ));
                }
            },
            (other, _) => {
                return compile_err(&format!("unknown option `{other}` in #[logicsig]"));
            }
        }
    }

    let tokens: Vec<TokenTree> = item.into_iter().collect();
    let Some(fn_pos) = tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "fn"))
    else {
        return compile_err("#[puya_macros::logicsig] must be applied to a `fn` item");
    };
    let Some(TokenTree::Ident(fn_name_id)) = tokens.get(fn_pos + 1) else {
        return compile_err("#[puya_macros::logicsig] expected function name after `fn`");
    };
    let fn_name = fn_name_id.to_string();

    let Some(params_group) = tokens[fn_pos + 2..].iter().find_map(|tt| match tt {
        TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis => Some(g),
        _ => None,
    }) else {
        return compile_err("#[puya_macros::logicsig] expected parameter list");
    };

    let param_toks: Vec<TokenTree> = params_group.stream().into_iter().collect();
    let mut params: Vec<MethodParam> = Vec::new();
    for pchunk in split_top_level_commas(&param_toks) {
        let Some(colon_pos) = pchunk
            .iter()
            .position(|tt| matches!(tt, TokenTree::Punct(p) if p.as_char() == ':'))
        else {
            return compile_err("expected `name: Type` in #[logicsig] parameter");
        };
        let name = match parse_param_name(&pchunk[..colon_pos], params.len()) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let ty_str = tokens_to_string(&pchunk[colon_pos + 1..]);
        let kind = classify_param_kind(&ty_str);
        params.push(MethodParam {
            name,
            ty_str,
            kind,
            resource_kind: None,
        });
    }

    let txn_indices: Vec<usize> = params
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind != ParamKind::Abi)
        .map(|(i, _)| i)
        .collect();
    let abi_indices: Vec<usize> = params
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind == ParamKind::Abi)
        .map(|(i, _)| i)
        .collect();

    let mut decode_lines = String::new();
    let total_txns = txn_indices.len();
    for (txn_pos, &param_idx) in txn_indices.iter().enumerate() {
        let offset = total_txns - txn_pos;
        let param = &params[param_idx];
        decode_lines.push_str(&format!(
            "    let __puya_arg_{param_idx} = <{}>::from_group_index(puya_sdk::tx::group_index() - {offset});\n",
            param.ty_str
        ));
    }

    let decode_fn = if validate_encoding {
        "arc4_decode"
    } else {
        "arc4_decode_unchecked"
    };
    for (abi_pos, &param_idx) in abi_indices.iter().enumerate() {
        let param = &params[param_idx];
        decode_lines.push_str(&format!(
            "    let __puya_arg_{param_idx} = <{} as puya_sdk::Arc4Codec>::{decode_fn}(puya_sdk::lsig::arg({abi_pos}));\n",
            param.ty_str
        ));
    }

    let call_args: Vec<String> = (0..params.len())
        .map(|i| format!("__puya_arg_{i}"))
        .collect();

    let mut meta_attrs = String::new();
    if let Some(ver) = avm_version {
        meta_attrs.push_str(&format!("#[doc(alias = \"__puya_avm_version:{ver}\")]\n"));
    }
    if let Some(salt) = autosalt {
        meta_attrs.push_str(&format!("#[doc(alias = \"__puya_autosalt:{salt}\")]\n"));
    }

    let entry_code = format!(
        r#"
{meta_attrs}#[unsafe(export_name = "__puya_logicsig")]
pub extern "C" fn __puya_logicsig_entry() -> u64 {{
{decode_lines}    puya_sdk::lsig::LogicSigReturn::into_approval({fn_name}({args}))
}}
"#,
        args = call_args.join(", "),
    );

    let mut out: TokenStream = "#[inline(always)]\n".parse().expect("valid inline attr");
    out.extend(tokens);
    let entry_ts: TokenStream = entry_code.parse().expect("valid logicsig entry");
    out.extend(entry_ts);
    out
}
