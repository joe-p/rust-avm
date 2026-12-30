//! Shared backend entry points and compiler-path helpers.
//!
//! MIR lowering itself lives in `crate::puya_backend::lower` (Puya IR backend).

use std::collections::BTreeMap;

use rustc_hir::def_id::DefId;
use rustc_middle::ty::TyCtxt;

/// Compiled outputs produced for a crate (approval TEAL + source map + assembled
/// bytecode, optional clear TEAL + source map + bytecode, optional standalone LogicSig
/// TEAL + source map + bytecode, optional ARC-56 JSON).
#[derive(Clone, Debug, Default)]
pub struct CompiledAvmCrate {
    pub approval_teal: Option<String>,
    pub approval_sourcemap: Option<String>,
    pub approval_bytecode: Option<Vec<u8>>,
    pub clear_teal: Option<String>,
    pub clear_sourcemap: Option<String>,
    pub clear_bytecode: Option<Vec<u8>>,
    pub logicsig_teal: Option<String>,
    pub logicsig_sourcemap: Option<String>,
    pub logicsig_bytecode: Option<Vec<u8>>,
    pub arc56_json: Option<String>,
    /// ARC-56 template variable display types keyed by stripped template name (e.g.
    /// `SUNSET_CALLER` -> `address`, `GREETING` -> `string`, `COUNT` -> `uint64`).
    ///
    /// Populated from concrete Rust type arguments captured during lowering, falling back to
    /// the legacy AVM execution labels (`AVMUint64` / `AVMBytes`) when no type information is
    /// available. This is kept separate from `arc56_json`'s current AVM-label emission so the
    /// ARC-56 renderer can consume these typed display names directly.
    pub template_var_types: BTreeMap<String, String>,
}

/// Discovers AVM entry points in the local crate and lowers each reachable call graph
/// into a standalone TEAL v11+ program, plus optional ARC-56 JSON if a `#[contract]` is present.
pub fn codegen_avm_crate<'tcx>(tcx: TyCtxt<'tcx>) -> CompiledAvmCrate {
    crate::puya_backend::lower::compile_avm_crate_puya(tcx)
}

/// Returns a stable `crate::module::item` path without a crate disambiguator hash
/// and without querying `trimmed_def_paths`.
pub(crate) fn canonical_def_path(tcx: TyCtxt<'_>, def_id: DefId) -> String {
    let crate_name = tcx.crate_name(def_id.krate);
    let rest = tcx.def_path(def_id).to_string_no_crate_verbose();
    format!("{crate_name}{rest}")
}
