//! `#[avm_sdk::interface]` trait expansion and `interface_stub_impl!` macro.
//!
//! An interface trait carries ARC-4 method declarations using the same `#[method(...)]`
//! options as contract methods. The macro lowers declarations into default no-op/abort
//! stubs, attaches the same ARC-56 method metadata aliases used by `#[contract] impl`,
//! and synthesizes a hidden `__avm_interface_dispatch` trait method used by contract
//! routers as a fallback after explicitly implemented contract methods.

use proc_macro::{Delimiter, Group, TokenStream, TokenTree};

use crate::contract::{
    AbiMethodSpec, AttrVal, CreateMode, DispatchSelector, MethodParam, canonical_oc_name,
    classify_param_kind, classify_resource_kind, compile_err, emit_interface_abi_dispatch,
    method_params_group, parse_attr_items, parse_method_return_type, parse_outer_attr,
    parse_param_name, reject_method_qualifiers, split_top_level_commas, tokens_to_string,
};
use crate::sha512_256::arc4_selector;

struct ParsedMethod {
    spec: AbiMethodSpec,
    aliases: String,
}

#[allow(clippy::too_many_arguments)]
fn parse_method_attrs(
    items: Vec<(String, AttrVal)>,
    trait_name: &str,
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
    let escaped_trait = trait_name.replace('\\', "\\\\").replace('"', "\\\"");
    let mut aliases = format!(
        "#[allow(unused_variables)]\n#[doc(alias = \"__avm_abi_method:{escaped_trait}:{abi_name}:{readonly}:{create_str}:{oc_list}:{res_str}\")]\n"
    );
    if let Some(sig) = &abi_override {
        let escaped_sig = sig.replace('\\', "\\\\").replace('"', "\\\"");
        aliases.push_str(&format!(
            "#[doc(alias = \"__avm_abi_override:{escaped_sig}\")]\n"
        ));
    }
    for (arg_name, src, data) in &default_args {
        let safe_data = data.replace(':', "\\:").replace('"', "\\\"");
        aliases.push_str(&format!(
            "#[doc(alias = \"__avm_default_arg:{arg_name}:{src}:{safe_data}\")]\n"
        ));
    }
    for ev in &method_events {
        let safe_ev = ev.replace('"', "\\\"");
        aliases.push_str(&format!(
            "#[doc(alias = \"__avm_method_event:{safe_ev}\")]\n"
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

/// Expands `#[avm_sdk::interface]` on a Rust trait declaration.
pub fn expand_interface(item: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = item.into_iter().collect();
    let Some(trait_pos) = tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "trait"))
    else {
        return compile_err("#[avm_sdk::interface] can only be applied to a `trait`");
    };
    let Some(TokenTree::Ident(trait_name_ident)) = tokens.get(trait_pos + 1) else {
        return compile_err("#[avm_sdk::interface] expected a trait name");
    };
    let trait_name = trait_name_ident.to_string();
    let Some(body_rel) = tokens[trait_pos + 2..]
        .iter()
        .position(|tt| matches!(tt, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace))
    else {
        return compile_err("#[avm_sdk::interface] expected a trait body `{ ... }`");
    };
    let body_pos = trait_pos + 2 + body_rel;
    let TokenTree::Group(body_group) = &tokens[body_pos] else {
        unreachable!()
    };
    let body_tokens: Vec<TokenTree> = body_group.stream().into_iter().collect();

    // Validate the trait header (generated clients require plain non-generic traits).
    for tt in &tokens[..trait_pos] {
        if let TokenTree::Ident(id) = tt {
            let name = id.to_string();
            if matches!(name.as_str(), "unsafe" | "auto") {
                return compile_err(&format!(
                    "`{name}` interface trait `{trait_name}` is not supported by generated typed call clients"
                ));
            }
        }
    }
    let mut has_supertraits = false;
    let mut seen_supertrait_colon = false;
    let mut angle_depth: usize = 0;
    for tt in &tokens[trait_pos + 2..body_pos] {
        match tt {
            TokenTree::Punct(p) if p.as_char() == '<' => {
                // Generic parameters on the trait itself (`trait Foo<T>`) are unsupported, but
                // angle brackets inside a supertrait bound (`trait Foo: Deref<Target = S>`) are
                // allowed.
                if !seen_supertrait_colon && angle_depth == 0 {
                    return compile_err(&format!(
                        "generic interface trait `{trait_name}` is not supported by generated typed call clients"
                    ));
                }
                angle_depth += 1;
            }
            TokenTree::Punct(p) if p.as_char() == '>' => {
                angle_depth = angle_depth.saturating_sub(1);
            }
            TokenTree::Punct(p) if p.as_char() == ':' && angle_depth == 0 => {
                // Preserve supertraits such as `Deref<Target = State>`; default method bodies
                // rely on the `Self: supertrait` bound for auto-deref field access.
                if !seen_supertrait_colon {
                    seen_supertrait_colon = true;
                    has_supertraits = true;
                }
            }
            TokenTree::Ident(id) if id.to_string() == "where" && angle_depth == 0 => {
                return compile_err(&format!(
                    "`where` clauses on interface trait `{trait_name}` are not supported by generated typed call clients"
                ));
            }
            _ => {}
        }
    }
    let mut vis_tokens: Vec<TokenTree> = Vec::new();
    for (idx, tt) in tokens[..trait_pos].iter().enumerate() {
        if let TokenTree::Ident(id) = tt
            && id.to_string() == "pub"
        {
            vis_tokens.push(tt.clone());
            if let Some(TokenTree::Group(g)) = tokens.get(idx + 1)
                && g.delimiter() == Delimiter::Parenthesis
            {
                vis_tokens.push(tokens[idx + 1].clone());
            }
        }
    }
    let vis_prefix = if vis_tokens.is_empty() {
        String::new()
    } else {
        format!("{} ", tokens_to_string(&vis_tokens))
    };

    let mut transformed_items = TokenStream::new();
    let mut specs: Vec<AbiMethodSpec> = Vec::new();
    let mut has_create = false;
    let mut i = 0;
    while i < body_tokens.len() {
        let item_start = i;
        let mut method_attr: Option<Vec<(String, AttrVal)>> = None;
        let mut kept_attrs: Vec<TokenTree> = Vec::new();
        while i < body_tokens.len() {
            if let Some((attr_name, args, next)) = parse_outer_attr(&body_tokens, i) {
                if attr_name == "method" {
                    method_attr = Some(args.map(|a| parse_attr_items(&a)).unwrap_or_default());
                    i = next;
                    continue;
                }
                kept_attrs.extend_from_slice(&body_tokens[i..next]);
                i = next;
                continue;
            }
            break;
        }
        let sig_start = i;
        let mut item_end = i;
        let mut fn_pos = None;
        while item_end < body_tokens.len() {
            match &body_tokens[item_end] {
                TokenTree::Ident(id) if id.to_string() == "fn" && fn_pos.is_none() => {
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
        let Some(items) = method_attr else {
            if let Some(fn_idx) = fn_pos {
                let has_body_item = matches!(
                    body_tokens.get(item_end.wrapping_sub(1)),
                    Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace
                );
                if !has_body_item
                    && let Some(TokenTree::Ident(name)) = body_tokens.get(fn_idx + 1)
                {
                    return compile_err(&format!(
                        "interface method `{trait_name}::{}` must be annotated with #[method] (generated typed call clients require all required trait methods to be ABI methods)",
                        name
                    ));
                }
            }
            transformed_items.extend(kept_attrs);
            transformed_items.extend(body_tokens[sig_start..item_end].iter().cloned());
            i = item_end;
            continue;
        };
        let Some(fn_idx) = fn_pos else {
            return compile_err("#[method] can only be applied to `fn` items");
        };
        let Some(TokenTree::Ident(fn_name_ident)) = body_tokens.get(fn_idx + 1) else {
            return compile_err("expected function name after `fn`");
        };
        let rust_name = fn_name_ident.to_string();
        let method_label = format!("{trait_name}::{rust_name}");
        if let Err(e) = reject_method_qualifiers(&body_tokens[sig_start..fn_idx], &method_label) {
            return e;
        }
        let params_group = match method_params_group(&body_tokens, fn_idx, &method_label) {
            Ok(g) => g,
            Err(e) => return e,
        };

        let has_body = matches!(
            body_tokens.get(item_end.wrapping_sub(1)),
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace
        );
        let after_params_end = item_end - 1;
        let after_params = &body_tokens[fn_idx + 3..after_params_end];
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
                    return compile_err(
                        "interface methods must take `&self` or `&mut self` (by-value `self` is unsupported)",
                    );
                }
                has_receiver = true;
                continue;
            }
            let Some(colon_pos) = pchunk
                .iter()
                .position(|tt| matches!(tt, TokenTree::Punct(p) if p.as_char() == ':'))
            else {
                return compile_err("expected `name: Type` in interface method parameter");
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
            return compile_err("interface methods must have a `&self` or `&mut self` receiver");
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
        if matches!(spec.create_mode, CreateMode::Require | CreateMode::Allow) {
            has_create = true;
        }

        let alias_ts: TokenStream = aliases.parse().expect("valid interface method aliases");
        transformed_items.extend(alias_ts);
        transformed_items.extend(kept_attrs);
        transformed_items.extend(body_tokens[sig_start..item_end - 1].iter().cloned());
        if !has_body {
            let body_ts: TokenStream = if ret_is_unit {
                TokenStream::new()
            } else {
                "avm_sdk::abort()".parse().expect("valid abort expr")
            };
            transformed_items.extend(std::iter::once(TokenTree::Group(Group::new(
                Delimiter::Brace,
                body_ts,
            ))));
        } else {
            transformed_items.extend(std::iter::once(body_tokens[item_end - 1].clone()));
        }
        specs.push(spec);
        i = item_end;
    }

    // Hidden selector dispatcher used as a contract router fallback.
    let mut dispatch = String::new();
    dispatch.push_str(
        "#[doc(hidden)]\n#[allow(unused_mut, unused_variables, dead_code)]\nfn __avm_interface_dispatch(&mut self, __avm_selector: avm_sdk::Bytes) -> bool {\n",
    );
    let spec_refs: Vec<&AbiMethodSpec> = specs.iter().collect();
    emit_interface_abi_dispatch(
        &mut dispatch,
        "Self",
        &spec_refs,
        "        ",
        DispatchSelector::Var("__avm_selector"),
    );
    dispatch.push_str("}\n");
    dispatch.push_str(&format!(
        "#[doc(hidden)]\n#[allow(non_upper_case_globals, dead_code)]\nconst __AVM_INTERFACE_HAS_CREATE: bool = {has_create};\n"
    ));
    let dispatch_ts: TokenStream = dispatch.parse().expect("valid interface dispatch method");
    transformed_items.extend(dispatch_ts);

    let meta_attr: TokenStream = "#[doc(alias = \"__avm_interface\")]\n"
        .parse()
        .expect("valid interface alias");
    let mut out = TokenStream::new();
    out.extend(meta_attr);
    out.extend(tokens[..body_pos].iter().cloned());
    out.extend(std::iter::once(TokenTree::Group(Group::new(
        Delimiter::Brace,
        transformed_items,
    ))));
    out.extend(tokens[body_pos + 1..].iter().cloned());

    // The stateless generated client marker `__AvmClientMarker` cannot satisfy arbitrary
    // supertraits (e.g. `Deref<Target = State>`), so only emit the companion typed call client
    // for plain traits without supertraits.
    if !has_supertraits {
        match crate::abi_client::generate_interface_client(&trait_name, &vis_prefix, &specs) {
            Ok(client_ts) => out.extend(client_ts),
            Err(e) => return e,
        }
    }
    out
}

/// `interface_stub_impl!(InterfaceTrait for Contract)` generates an empty trait impl,
/// inheriting all default stub methods and dispatch metadata from `#[avm_sdk::interface]`.
pub fn expand_interface_stub_impl(input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let Some(for_pos) = tokens
        .iter()
        .position(|tt| matches!(tt, TokenTree::Ident(id) if id.to_string() == "for"))
    else {
        return compile_err("interface_stub_impl! expects `Trait for Type`");
    };
    let trait_tokens: Vec<TokenTree> = tokens[..for_pos]
        .iter()
        .filter(|tt| !matches!(tt, TokenTree::Punct(p) if p.as_char() == ';'))
        .cloned()
        .collect();
    let type_tokens: Vec<TokenTree> = tokens[for_pos + 1..]
        .iter()
        .filter(|tt| !matches!(tt, TokenTree::Punct(p) if p.as_char() == ';'))
        .cloned()
        .collect();
    if trait_tokens.is_empty() || type_tokens.is_empty() {
        return compile_err("interface_stub_impl! expects `Trait for Type`");
    }
    let mut out = TokenStream::new();
    out.extend("impl ".parse::<TokenStream>().expect("valid impl keyword"));
    out.extend(trait_tokens);
    out.extend(" for ".parse::<TokenStream>().expect("valid for keyword"));
    out.extend(type_tokens);
    out.extend(std::iter::once(TokenTree::Group(Group::new(
        Delimiter::Brace,
        TokenStream::new(),
    ))));
    out
}
