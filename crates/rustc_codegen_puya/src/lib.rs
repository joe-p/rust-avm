#![feature(rustc_private)]

extern crate rustc_abi;
extern crate rustc_attr_ir;
extern crate rustc_codegen_ssa;
extern crate rustc_data_structures;
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_index;
extern crate rustc_metadata;
extern crate rustc_middle;
extern crate rustc_session;
extern crate rustc_span;
extern crate rustc_structures;

mod arc56;
mod attrs;
mod contract_traits;
mod layout;
mod lower;
mod puya_backend;
mod sha512_256;
mod validate;

use std::any::Any;
use std::fs;
use std::path::PathBuf;

use rustc_codegen_ssa::back::archive::ArArchiveBuilderBuilder;
use rustc_codegen_ssa::back::link::link_binary;
use rustc_codegen_ssa::traits::CodegenBackend;
use rustc_codegen_ssa::{CompiledModules, CrateInfo};
use rustc_metadata::EncodedMetadata;
use rustc_middle::dep_graph::IncrCompSession;
use rustc_middle::ty::TyCtxt;
use rustc_session::Session;
use rustc_session::config::OutputFilenames;
use rustc_session::output::{OutputType, out_filename};
use rustc_structures::CrateType;

use crate::lower::{CompiledAvmCrate, codegen_avm_crate};

pub struct AvmCodegenBackend;

/// Payload carried from `codegen_crate` -> `join_codegen` -> `perform_lto`.
struct OngoingAvmCodegen {
    crate_name: String,
    compiled: CompiledAvmCrate,
    out_dir: PathBuf,
}

impl CodegenBackend for AvmCodegenBackend {
    fn name(&self) -> &'static str {
        "puya"
    }

    fn target_cpu(&self, _sess: &Session) -> String {
        "generic".to_string()
    }

    fn codegen_crate<'tcx>(&self, tcx: TyCtxt<'tcx>) -> Box<dyn Any> {
        let crate_name = tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE).to_string();
        let compiled = codegen_avm_crate(tcx);

        let exe_path = tcx.output_filenames(()).path(OutputType::Exe);
        let out_dir = exe_path
            .as_path()
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));

        Box::new(OngoingAvmCodegen {
            crate_name,
            compiled,
            out_dir,
        })
    }

    fn join_codegen(
        &self,
        ongoing_codegen: Box<dyn Any>,
        _sess: &Session,
        _incr_comp_session: Option<&mut IncrCompSession>,
    ) -> Box<dyn Any> {
        ongoing_codegen
    }

    fn perform_lto(
        &self,
        ongoing_codegen: Box<dyn Any>,
        sess: &Session,
        _incr_comp_session: Option<&mut IncrCompSession>,
        _crate_info: &CrateInfo,
    ) -> CompiledModules {
        let ongoing = *ongoing_codegen
            .downcast::<OngoingAvmCodegen>()
            .expect("expected OngoingAvmCodegen");

        // Remove any previous artifact files for this crate in the same Cargo output
        // directory so removed clear/logicsig entry points don't leave stale artifacts.
        for suffix in [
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
        ] {
            let _ = fs::remove_file(
                ongoing
                    .out_dir
                    .join(format!("{}.{suffix}", ongoing.crate_name)),
            );
        }

        // Emit `<crate>.approval.teal`, `<crate>.clear.teal`, VLQ `.teal.map` source maps,
        // assembled `.bin` bytecode, and optional `<crate>.arc56.json` into the output
        // directory.
        if let Some(approval) = &ongoing.compiled.approval_teal {
            let path = ongoing
                .out_dir
                .join(format!("{}.approval.teal", ongoing.crate_name));
            if let Err(err) = fs::write(&path, approval) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(approval_map) = &ongoing.compiled.approval_sourcemap {
            let path = ongoing
                .out_dir
                .join(format!("{}.approval.teal.map", ongoing.crate_name));
            if let Err(err) = fs::write(&path, approval_map) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(approval_bin) = &ongoing.compiled.approval_bytecode {
            let path = ongoing
                .out_dir
                .join(format!("{}.approval.bin", ongoing.crate_name));
            if let Err(err) = fs::write(&path, approval_bin) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(clear) = &ongoing.compiled.clear_teal {
            let path = ongoing
                .out_dir
                .join(format!("{}.clear.teal", ongoing.crate_name));
            if let Err(err) = fs::write(&path, clear) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(clear_map) = &ongoing.compiled.clear_sourcemap {
            let path = ongoing
                .out_dir
                .join(format!("{}.clear.teal.map", ongoing.crate_name));
            if let Err(err) = fs::write(&path, clear_map) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(clear_bin) = &ongoing.compiled.clear_bytecode {
            let path = ongoing
                .out_dir
                .join(format!("{}.clear.bin", ongoing.crate_name));
            if let Err(err) = fs::write(&path, clear_bin) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(lsig) = &ongoing.compiled.logicsig_teal {
            let path = ongoing
                .out_dir
                .join(format!("{}.lsig.teal", ongoing.crate_name));
            if let Err(err) = fs::write(&path, lsig) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(lsig_map) = &ongoing.compiled.logicsig_sourcemap {
            let path = ongoing
                .out_dir
                .join(format!("{}.lsig.teal.map", ongoing.crate_name));
            if let Err(err) = fs::write(&path, lsig_map) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(lsig_bin) = &ongoing.compiled.logicsig_bytecode {
            let path = ongoing
                .out_dir
                .join(format!("{}.lsig.bin", ongoing.crate_name));
            if let Err(err) = fs::write(&path, lsig_bin) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        if let Some(arc56) = &ongoing.compiled.arc56_json {
            let path = ongoing
                .out_dir
                .join(format!("{}.arc56.json", ongoing.crate_name));
            if let Err(err) = fs::write(&path, arc56) {
                sess.dcx()
                    .fatal(format!("failed to write {}: {err}", path.display()));
            }
        }

        CompiledModules {
            modules: Vec::new(),
            allocator_module: None,
        }
    }

    fn link(
        &self,
        sess: &Session,
        compiled_modules: CompiledModules,
        crate_info: CrateInfo,
        metadata: EncodedMetadata,
        outputs: &OutputFilenames,
    ) {
        // If this compilation only produces library/rlib artifacts (e.g., `core`,
        // `compiler_builtins`, `puya-sdk`), delegate directly to rustc's standard archive
        // linker so metadata `.rlib` files are 100% compatible with rustc's loader.
        let only_rlib = !crate_info.crate_types.is_empty()
            && crate_info
                .crate_types
                .iter()
                .all(|ct| *ct == CrateType::Rlib);

        if only_rlib {
            link_binary(
                sess,
                &ArArchiveBuilderBuilder,
                compiled_modules,
                crate_info,
                metadata,
                outputs,
                self.name(),
            );
            return;
        }

        let crate_name = crate_info.local_crate_name;

        for &crate_type in &crate_info.crate_types {
            if !outputs.outputs.should_link() {
                continue;
            }

            let output = out_filename(sess, crate_type, outputs, crate_name);
            let out_path = output.file_for_writing(outputs, OutputType::Exe, crate_name.as_str());
            let out_dir = out_path
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));

            match crate_type {
                CrateType::Rlib => {
                    // Mixed crate-type target: delegate rlib via standard link_binary is not
                    // possible once metadata is moved, so emit `.rmeta` directly if needed.
                    if let Err(err) = fs::write(&out_path, metadata.stub_or_full()) {
                        sess.dcx().fatal(format!(
                            "failed to write rlib {}: {err}",
                            out_path.display()
                        ));
                    }
                }
                CrateType::Executable
                | CrateType::Cdylib
                | CrateType::Dylib
                | CrateType::StaticLib => {
                    // Copy the generated `<crate>.approval.teal` (or standalone `<crate>.teal`
                    // for LogicSigs) to Cargo's expected output path.
                    let approval_path =
                        out_dir.join(format!("{}.approval.teal", crate_name.as_str()));
                    let lsig_path = out_dir.join(format!("{}.lsig.teal", crate_name.as_str()));
                    let content = if approval_path.exists() {
                        fs::read(&approval_path).unwrap_or_default()
                    } else if lsig_path.exists() {
                        fs::read(&lsig_path).unwrap_or_default()
                    } else {
                        b"#pragma version 11\npushint 1\nreturn\n".to_vec()
                    };

                    if let Err(err) = fs::write(&out_path, content) {
                        sess.dcx().fatal(format!(
                            "failed to write TEAL output {}: {err}",
                            out_path.display()
                        ));
                    }
                }
                CrateType::ProcMacro | CrateType::Sdylib => {}
            }

            if sess.opts.json_artifact_notifications {
                sess.dcx().emit_artifact_notification(&out_path, "link");
            }
        }
    }
}

#[unsafe(no_mangle)]
pub fn __rustc_codegen_backend() -> Box<dyn CodegenBackend> {
    Box::new(AvmCodegenBackend)
}
