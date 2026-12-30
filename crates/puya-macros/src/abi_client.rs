//! Generated typed call clients for `#[puya_sdk::contract]` traits and contract methods.
//!
//! Clients never hash syntactic Rust type tokens in the proc macro. Instead each generated
//! constructor resolves its 4-byte selector through the backend `arc4_method_selector`
//! intrinsic (`puya_sdk::arc4::method_selector`) using the trait/contract method item, so type
//! aliases, `#[arc4_struct]`/`#[packed]` expansions, `name = "..."` and `abi = "..."` overrides
//! match the contract router exactly.

use proc_macro::TokenStream;

use crate::contract::{AbiMethodSpec, MethodParam, ParamKind, compile_err, strip_raw_ident};

const MAX_TXN_PARAMS: usize = 15;
const MAX_ABI_ARGS: usize = 26;
const PACKED_HEAD_LEN: usize = 14;
const MAX_RESOURCE_REFS_PER_KIND: usize = 8;

enum Target<'a> {
    Trait {
        trait_name: &'a str,
        use_dyn_selector: bool,
    },
    Contract,
}

impl<'a> Target<'a> {
    fn selector_expr(&self, rust_name: &str) -> String {
        match self {
            Target::Trait {
                trait_name,
                use_dyn_selector: false,
            } => format!(
                "puya_sdk::arc4::method_selector(<__PuyaClientMarker as super::{trait_name}>::{rust_name})"
            ),
            Target::Trait {
                trait_name,
                use_dyn_selector: true,
            } => format!(
                "puya_sdk::arc4::method_selector(<dyn super::{trait_name} as super::{trait_name}>::{rust_name})"
            ),
            Target::Contract => format!("puya_sdk::arc4::method_selector(Self::{rust_name})"),
        }
    }
}

/// Generates the collision-safe companion client module emitted next to a method-bearing
/// `#[puya_sdk::contract]` trait: `__puya_client_<TraitName>` with the same visibility as the
/// trait.
///
/// Traits without supertraits use a local marker type implementing the trait. Traits with
/// supertraits select methods through `<dyn super::Trait as super::Trait>::method` so the
/// generated module does not need to implement arbitrary (possibly transitive) supertraits.
pub(crate) fn generate_trait_client(
    trait_name: &str,
    vis_prefix: &str,
    specs: &[AbiMethodSpec],
    has_supertraits: bool,
) -> Result<TokenStream, TokenStream> {
    let module_name = format!("__puya_client_{}", strip_raw_ident(trait_name));
    let target = Target::Trait {
        trait_name,
        use_dyn_selector: has_supertraits,
    };
    let mut body = String::new();
    for spec in specs {
        let label = format!("{trait_name}::{}", spec.rust_name);
        let fn_src = generate_method_fn(spec, &target, &label, "pub ", false)?;
        body.push_str(&indent_lines(&fn_src, "    "));
        body.push('\n');
    }

    let marker_defs = if has_supertraits {
        String::new()
    } else {
        format!(
            "\x20   struct __PuyaClientMarker;\n\x20   impl super::{trait_name} for __PuyaClientMarker {{}}\n\n"
        )
    };
    let src = format!(
        "#[doc(hidden)]\n\
         #[allow(non_snake_case, non_camel_case_types, dead_code, unused_variables, unused_imports, unused_mut, clippy::too_many_arguments)]\n\
         {vis_prefix}mod {module_name} {{\n\
         \x20   use super::*;\n\n\
         {marker_defs}{body}}}\n"
    );
    src.parse::<TokenStream>().map_err(|_| {
        compile_err(&format!(
            "failed to generate typed call client module for contract trait `{trait_name}`"
        ))
    })
}

/// Generates inherent `Contract::__puya_call_<method>` constructors appended to a
/// `#[contract] impl` block.
pub(crate) fn generate_contract_clients(
    contract_name: &str,
    specs: &[AbiMethodSpec],
) -> Result<TokenStream, TokenStream> {
    let target = Target::Contract;
    let mut src = String::new();
    for spec in specs {
        let label = format!("{contract_name}::{}", spec.rust_name);
        let fn_src = generate_method_fn(spec, &target, &label, "pub ", true)?;
        src.push_str(&fn_src);
        src.push('\n');
    }
    src.parse::<TokenStream>().map_err(|_| {
        compile_err(&format!(
            "failed to generate typed call clients for contract `{contract_name}`"
        ))
    })
}

fn generate_method_fn(
    spec: &AbiMethodSpec,
    target: &Target<'_>,
    label: &str,
    vis: &str,
    contract_method: bool,
) -> Result<String, TokenStream> {
    let txn_params: Vec<(usize, &MethodParam)> = spec
        .params
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind != ParamKind::Abi)
        .collect();
    let abi_params: Vec<(usize, &MethodParam)> = spec
        .params
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind == ParamKind::Abi)
        .collect();

    if txn_params.len() > MAX_TXN_PARAMS {
        return Err(compile_err(&format!(
            "generated typed call client for `{label}` supports at most {MAX_TXN_PARAMS} transaction parameters (found {}); an AVM inner group holds at most 16 transactions including the application call",
            txn_params.len()
        )));
    }
    if abi_params.len() > MAX_ABI_ARGS {
        return Err(compile_err(&format!(
            "generated typed call client for `{label}` supports at most {MAX_ABI_ARGS} ABI arguments (found {}); arguments after the 14th are packed into an ARC-4 tuple limited to 12 elements",
            abi_params.len()
        )));
    }

    // Signature parameter names keep declared spellings (including raw identifiers) unless they
    // collide with the generated `app_id` parameter or the reserved `__puya_*` namespace.
    let mut bindings: Vec<String> = Vec::with_capacity(spec.params.len());
    for (idx, param) in spec.params.iter().enumerate() {
        let raw = param.name.trim();
        let canonical = raw.strip_prefix("r#").unwrap_or(raw);
        let binding = if raw.is_empty()
            || canonical == "_"
            || canonical == "app_id"
            || canonical.starts_with("__puya")
        {
            format!("__puya_param_{idx}")
        } else {
            raw.to_string()
        };
        bindings.push(binding);
    }

    let mut generics: Vec<String> = Vec::new();
    let mut signature_params: Vec<String> = vec!["app_id: puya_sdk::AppId".to_string()];
    let mut abi_types: Vec<String> = Vec::new();
    let mut abi_exprs: Vec<String> = Vec::new();
    let mut txn_types: Vec<String> = Vec::new();
    let mut txn_exprs: Vec<String> = Vec::new();
    let mut accounts: Vec<String> = Vec::new();
    let mut assets: Vec<String> = Vec::new();
    let mut applications: Vec<String> = Vec::new();
    let mut account_count: usize = 0;
    let mut asset_count: usize = 0;
    let mut application_count: usize = 0;

    for (idx, param) in spec.params.iter().enumerate() {
        let binding = &bindings[idx];
        let declared_ty = param.ty_str.trim().to_string();
        let sig_ty = match param.kind {
            ParamKind::Abi => declared_ty.clone(),
            ParamKind::TxnPayment => "puya_sdk::arc4::AbiPayment".to_string(),
            ParamKind::TxnKeyReg => "puya_sdk::arc4::AbiKeyRegistration".to_string(),
            ParamKind::TxnAssetConfig => "puya_sdk::arc4::AbiAssetConfig".to_string(),
            ParamKind::TxnAssetTransfer => "puya_sdk::arc4::AbiAssetTransfer".to_string(),
            ParamKind::TxnAssetFreeze => "puya_sdk::arc4::AbiAssetFreeze".to_string(),
            ParamKind::TxnAppCall => "puya_sdk::arc4::AbiApplicationCall".to_string(),
            ParamKind::TxnAny => {
                let generic = format!("__PuyaTxn{idx}");
                generics.push(format!("{generic}: puya_sdk::arc4::AbiTxnSpec"));
                generic
            }
        };
        signature_params.push(format!("{binding}: {sig_ty}"));

        if param.kind == ParamKind::Abi {
            if let Some(resource_kind) = param.resource_kind {
                let static_index = match resource_kind {
                    "account" => {
                        let v = account_count + 1;
                        account_count += 1;
                        accounts.push(binding.clone());
                        v
                    }
                    "asset" => {
                        let v = asset_count;
                        asset_count += 1;
                        assets.push(binding.clone());
                        v
                    }
                    "application" => {
                        let v = application_count + 1;
                        application_count += 1;
                        applications.push(binding.clone());
                        v
                    }
                    _ => unreachable!("classify_resource_kind returns only account/asset/application"),
                };
                abi_types.push("u8".to_string());
                abi_exprs.push(format!("{static_index}u8"));
            } else {
                abi_types.push(declared_ty);
                abi_exprs.push(binding.clone());
            }
        } else {
            let ty = match param.kind {
                ParamKind::TxnPayment => "puya_sdk::arc4::AbiPayment".to_string(),
                ParamKind::TxnKeyReg => "puya_sdk::arc4::AbiKeyRegistration".to_string(),
                ParamKind::TxnAssetConfig => "puya_sdk::arc4::AbiAssetConfig".to_string(),
                ParamKind::TxnAssetTransfer => "puya_sdk::arc4::AbiAssetTransfer".to_string(),
                ParamKind::TxnAssetFreeze => "puya_sdk::arc4::AbiAssetFreeze".to_string(),
                ParamKind::TxnAppCall => "puya_sdk::arc4::AbiApplicationCall".to_string(),
                ParamKind::TxnAny => format!("__PuyaTxn{idx}"),
                ParamKind::Abi => unreachable!(),
            };
            txn_types.push(ty);
            txn_exprs.push(binding.clone());
        }
    }

    let account_note = "resource_encoding=\"index\"";
    for (kind_name, refs) in [
        ("account", &accounts),
        ("asset", &assets),
        ("application", &applications),
    ] {
        if refs.len() > MAX_RESOURCE_REFS_PER_KIND {
            return Err(compile_err(&format!(
                "generated typed call client for `{label}` supports at most {MAX_RESOURCE_REFS_PER_KIND} foreign {kind_name} references under {account_note} (found {})",
                refs.len()
            )));
        }
    }

    let args_info = if abi_types.is_empty() {
        ("()".to_string(), None)
    } else if abi_types.len() <= 15 {
        (
            tuple_type(&abi_types),
            Some(format!(".args({})", tuple_expr(&abi_exprs))),
        )
    } else {
        let head_types = tuple_type(&abi_types[..PACKED_HEAD_LEN]);
        let tail_types = tuple_type(&abi_types[PACKED_HEAD_LEN..]);
        let args_type = format!("puya_sdk::arc4::AbiPackedTailArgs<{head_types}, {tail_types}>");
        let args_expr = format!(
            "puya_sdk::arc4::AbiPackedTailArgs::new({}, {})",
            tuple_expr(&abi_exprs[..PACKED_HEAD_LEN]),
            tuple_expr(&abi_exprs[PACKED_HEAD_LEN..])
        );
        (args_type, Some(format!(".args({args_expr})")))
    };

    let txn_type = if txn_types.is_empty() {
        "()".to_string()
    } else {
        tuple_type(&txn_types)
    };
    let txns_call = if txn_exprs.is_empty() {
        None
    } else {
        Some(format!(".txns({})", tuple_expr(&txn_exprs)))
    };

    let ret_type = if spec.ret_is_unit || spec.ret_is_never {
        "puya_sdk::arc4::AbiVoid".to_string()
    } else {
        spec.ret_ty_str.trim().to_string()
    };

    let fn_name = if contract_method {
        format!("__puya_call_{}", strip_raw_ident(&spec.rust_name))
    } else {
        spec.rust_name.clone()
    };
    let generic_list = if generics.is_empty() {
        String::new()
    } else {
        format!("<{}>", generics.join(", "))
    };
    let selector_expr = target.selector_expr(&spec.rust_name);

    let mut out = String::new();
    if txn_params.is_empty() {
        out.push_str(&format!(
            "/// Generated typed call client for `{label}`.\n///\n/// No preceding inner transactions are emitted before the application call.\n"
        ));
    } else {
        let ordered: Vec<String> = txn_params
            .iter()
            .map(|(_, p)| strip_raw_ident(p.name.trim()).to_string())
            .collect();
        out.push_str(&format!(
            "/// Generated typed call client for `{label}`.\n///\n/// Preceding inner transactions are emitted in declaration order: `{}`. The application\n/// call is appended as the final transaction of the inner group, matching the router's\n/// reverse-offset `group_index - remaining` decoding.\n",
            ordered.join("`, `")
        ));
    }
    out.push_str("#[inline(always)]\n#[allow(clippy::too_many_arguments)]\n");
    out.push_str(&format!(
        "{vis}fn {fn_name}{generic_list}({}) -> puya_sdk::arc4::TypedAbiCall<{}, {}, {ret_type}> {{\n",
        signature_params.join(", "),
        args_info.0,
        txn_type
    ));
    out.push_str(&format!("    let __puya_sel = {selector_expr};\n"));
    out.push_str("    let __puya_call = puya_sdk::arc4::AbiCall::new(app_id, __puya_sel)");
    if let Some(args) = args_info.1 {
        out.push_str(&args);
    }
    if let Some(txns) = txns_call {
        out.push_str(&txns);
    }
    if !accounts.is_empty() {
        out.push_str(&format!(".accounts({})", tuple_expr(&accounts)));
    }
    if !assets.is_empty() {
        out.push_str(&format!(".assets({})", tuple_expr(&assets)));
    }
    if !applications.is_empty() {
        out.push_str(&format!(".applications({})", tuple_expr(&applications)));
    }
    out.push_str(";\n");
    out.push_str("    puya_sdk::arc4::TypedAbiCall::new(__puya_call)\n}\n");
    Ok(out)
}

fn tuple_type(elems: &[String]) -> String {
    match elems.len() {
        0 => "()".to_string(),
        1 => format!("({},)", elems[0]),
        _ => format!("({})", elems.join(", ")),
    }
}

fn tuple_expr(elems: &[String]) -> String {
    tuple_type(elems)
}

fn indent_lines(src: &str, prefix: &str) -> String {
    let mut out = String::new();
    for line in src.lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            out.push_str(prefix);
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

