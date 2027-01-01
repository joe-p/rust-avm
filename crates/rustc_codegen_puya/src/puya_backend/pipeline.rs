//! Puya IR -> Puya MIR -> Puya TEAL -> ussemble pipeline runner.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use puya_common::collections::OrderedMap;
use puya_common::{
    AvmType, CompileContext, DebugInfo, Log, LogLevel, LoggingContext, PuyaError, PuyaOptions,
    SourceAnnotations, SourceLocation,
};
use puya_ir::avm_ops::AVMOp;
use puya_ir::avm_ops::RunMode;
use puya_ir::context::IrCompileContext;
use puya_ir::models::{IrNode, IrNodeKind, Program, Register, Subroutine};
use puya_mir::ProgramMirContext;
use puya_teal::context::TealContext;
use puya_teal::models::TealProgram;
use puya_ussemble::{
    AssembledProgram, TemplateConstant, assemble_program, gather_template_variables,
};
use rustc_middle::ty::TyCtxt;
use rustc_span::DUMMY_SP;

use super::span;
use super::validation::validate_puya_rs_program;

/// Builds `PuyaOptions` for the puya-rs backend: optimization level from
/// `PUYA_OPT_LEVEL` (default 2), the requested target AVM version, and all output
/// flags disabled (puya-rs writes its own artifacts).
pub fn build_puya_options(target_avm_version: u32) -> PuyaOptions {
    PuyaOptions {
        optimization_level: super::puya_opt_level(),
        target_avm_version,
        debug_level: 1,
        ..PuyaOptions::default()
    }
}

#[derive(Debug, Clone)]
pub struct PipelineConfig {
    pub options: PuyaOptions,
    pub sources: SourceAnnotations,
    pub artifact_ref: String,
    pub teal_filename: Option<String>,
    pub template_constants: Option<OrderedMap<String, TemplateConstant>>,
    pub is_reference: bool,
    pub run_aggregate_lowering: bool,
    pub run_slot_elimination: bool,
}

impl PipelineConfig {
    pub fn new(
        options: PuyaOptions,
        sources: SourceAnnotations,
        artifact_ref: impl Into<String>,
    ) -> Self {
        Self {
            options,
            sources,
            artifact_ref: artifact_ref.into(),
            teal_filename: None,
            template_constants: None,
            is_reference: false,
            run_aggregate_lowering: true,
            run_slot_elimination: true,
        }
    }

    pub fn with_teal_filename(mut self, name: Option<String>) -> Self {
        self.teal_filename = name;
        self
    }

    pub fn with_template_constants(
        mut self,
        constants: Option<OrderedMap<String, TemplateConstant>>,
    ) -> Self {
        self.template_constants = constants;
        self
    }

    pub fn with_reference(mut self, is_reference: bool) -> Self {
        self.is_reference = is_reference;
        self
    }
}

#[derive(Debug, Clone)]
pub struct PipelineError {
    pub message: String,
    pub location: Option<SourceLocation>,
    pub logs: Vec<Log>,
}

impl std::fmt::Display for PipelineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for PipelineError {}

#[derive(Debug, Clone)]
pub struct PipelineOutput {
    pub teal: String,
    pub teal_program: TealProgram,
    pub assembled: AssembledProgram,
    pub source_map: String,
    pub debug_info: DebugInfo,
    pub template_variables: OrderedMap<String, AvmType>,
    pub logs: Vec<Log>,
}

impl PipelineOutput {
    pub fn sourcemap_json(&self) -> &str {
        &self.source_map
    }
}

fn drain_logs(logging: &mut LoggingContext) -> Vec<Log> {
    std::mem::take(&mut logging.logs)
}

fn first_error(logs: &[Log]) -> Option<Log> {
    logs.iter()
        .find(|log| log.level >= LogLevel::Error)
        .cloned()
}

fn fail_from_logs(logs: &[Log], fallback: Log) -> PipelineError {
    let chosen = first_error(logs).unwrap_or(fallback);
    PipelineError {
        message: chosen.message,
        location: chosen.location,
        logs: logs.to_vec(),
    }
}

fn check_stage(
    result: Result<(), String>,
    stage_logs: Vec<Log>,
    all_logs: &mut Vec<Log>,
    fallback_location: Option<SourceLocation>,
) -> Result<(), PipelineError> {
    let stage_error = first_error(&stage_logs);
    all_logs.extend(stage_logs);
    match result {
        Err(message) => {
            let has_same_error = first_error(all_logs).is_some_and(|log| log.message == message);
            if !has_same_error {
                all_logs.push(Log::new(
                    LogLevel::Error,
                    message.clone(),
                    fallback_location.clone(),
                ));
            }
            if has_same_error {
                Err(fail_from_logs(
                    all_logs,
                    Log::new(LogLevel::Error, message, fallback_location),
                ))
            } else {
                Err(PipelineError {
                    message,
                    location: fallback_location,
                    logs: all_logs.clone(),
                })
            }
        }
        Ok(()) => {
            if let Some(log) = stage_error {
                Err(PipelineError {
                    message: log.message,
                    location: log.location,
                    logs: all_logs.clone(),
                })
            } else {
                Ok(())
            }
        }
    }
}

fn check_puya_result(
    result: Result<(), PuyaError>,
    stage_logs: Vec<Log>,
    all_logs: &mut Vec<Log>,
    fallback_location: Option<SourceLocation>,
) -> Result<(), PipelineError> {
    let stage_error = first_error(&stage_logs);
    all_logs.extend(stage_logs);
    match result {
        Err(err) => {
            if stage_error.is_none() {
                all_logs.push(Log::new(
                    LogLevel::Error,
                    err.msg.clone(),
                    err.location.clone().or(fallback_location.clone()),
                ));
            }
            let chosen = stage_error.unwrap_or_else(|| {
                Log::new(
                    LogLevel::Error,
                    err.msg,
                    err.location.or(fallback_location.clone()),
                )
            });
            Err(PipelineError {
                message: chosen.message,
                location: chosen.location,
                logs: all_logs.clone(),
            })
        }
        Ok(()) => {
            if let Some(log) = stage_error {
                Err(PipelineError {
                    message: log.message,
                    location: log.location,
                    logs: all_logs.clone(),
                })
            } else {
                Ok(())
            }
        }
    }
}

fn run_mode_for_program(program: &Program) -> RunMode {
    match program.kind {
        puya_common::ProgramKind::Approval | puya_common::ProgramKind::ClearState => RunMode::App,
        puya_common::ProgramKind::LogicSignature => RunMode::Lsig,
    }
}

/// Evaluates a node to a `u64` constant when it is a literal or a register whose
/// (single) defining assignment is itself constant, folding safe comparisons.
fn const_u64_value(
    node: &IrNode,
    defs: &HashMap<Register, Option<IrNode>>,
    visited: &mut HashSet<Register>,
) -> Option<u64> {
    match &node.kind {
        IrNodeKind::UInt64Constant { value, .. } => Some(*value),
        IrNodeKind::Register(reg) => {
            if !visited.insert(reg.clone()) {
                return None;
            }
            let def = defs.get(reg)?.as_ref()?;
            const_u64_value(def, defs, visited)
        }
        IrNodeKind::Intrinsic { op, args, .. } if args.len() == 2 => {
            let lhs = const_u64_value(&args[0], defs, &mut visited.clone())?;
            let rhs = const_u64_value(&args[1], defs, &mut visited.clone())?;
            let result = match op {
                AVMOp::Eq => lhs == rhs,
                AVMOp::Neq => lhs != rhs,
                AVMOp::Lt => lhs < rhs,
                AVMOp::Lte => lhs <= rhs,
                AVMOp::Gt => lhs > rhs,
                AVMOp::Gte => lhs >= rhs,
                _ => return None,
            };
            Some(u64::from(result))
        }
        _ => None,
    }
}

/// Prunes branches whose condition is already compile-time constant and removes blocks
/// that become unreachable, so Puya optimization passes never inspect dead branches
/// containing sentinel constants (e.g. ARC-4 `u64::MAX` next-dynamic markers).
fn prune_constant_branches(sub: &mut Subroutine) {
    if sub.body.is_empty() {
        return;
    }
    let mut defs: HashMap<Register, Option<IrNode>> = HashMap::new();
    for block in &sub.body {
        for op in &block.ops {
            if let IrNodeKind::Assignment { targets, source } = &op.kind
                && targets.len() == 1
            {
                let target = targets[0].clone();
                match defs.get_mut(&target) {
                    None => {
                        defs.insert(target, Some((**source).clone()));
                    }
                    Some(existing) => *existing = None,
                }
            }
        }
    }
    let mut changed = false;
    for block in &mut sub.body {
        let Some(terminator) = &block.terminator else {
            continue;
        };
        let IrNodeKind::ConditionalBranch {
            condition,
            non_zero,
            zero,
        } = &terminator.kind
        else {
            continue;
        };
        let mut visited = HashSet::new();
        let Some(value) = const_u64_value(condition, &defs, &mut visited) else {
            continue;
        };
        let target = if value != 0 { *non_zero } else { *zero };
        block.terminator = Some(IrNode::new(
            terminator.source_location.clone(),
            IrNodeKind::Goto { target },
        ));
        changed = true;
    }
    if !changed {
        return;
    }
    let entry_id = sub.body[0].id;
    let mut reachable: HashSet<usize> = HashSet::new();
    let mut queue: Vec<usize> = vec![entry_id];
    let block_map: HashMap<usize, usize> = sub
        .body
        .iter()
        .enumerate()
        .map(|(idx, block)| (block.id, idx))
        .collect();
    while let Some(id) = queue.pop() {
        if !reachable.insert(id) {
            continue;
        }
        let Some(&idx) = block_map.get(&id) else {
            continue;
        };
        for succ in sub.body[idx].unique_successor_ids() {
            queue.push(succ);
        }
    }
    sub.body.retain(|block| reachable.contains(&block.id));
    // Recompute predecessors and drop phi args from removed predecessors.
    let mut preds: HashMap<usize, Vec<usize>> = HashMap::new();
    for block in &sub.body {
        for succ in block.unique_successor_ids() {
            preds.entry(succ).or_default().push(block.id);
        }
    }
    for block in &mut sub.body {
        let new_preds = preds.get(&block.id).cloned().unwrap_or_default();
        let pred_set: HashSet<usize> = new_preds.iter().copied().collect();
        block.predecessors = new_preds;
        for phi in &mut block.phis {
            phi.args.retain(|arg| pred_set.contains(&arg.through));
        }
    }
}

/// Adds the minimal embedded `_puya_lib` subroutines referenced by high-level aggregate/box
/// IR nodes emitted by the Rust bridge. Unused ones are removed by Puya's DCE pass.
fn add_embedded_puya_lib(program: &mut Program) {
    let existing: HashSet<String> = program
        .subroutines
        .iter()
        .map(|sub| sub.id.clone())
        .collect();
    for sub in super::puya_lib::embedded_subroutines() {
        if !existing.contains(&sub.id) {
            program.subroutines.push(sub);
        }
    }
}

/// Runs the complete Puya pipeline on `program`.
///
/// Stage order mirrors Puya's compiler:
/// optimize (SSA) -> lower aggregates -> optimize -> slot elimination ->
/// destructure -> validate -> MIR lowering + stack allocation -> TEAL lowering +
/// optimization -> TEAL emission -> assembly/debug info.
pub fn run_pipeline(
    program: &mut Program,
    config: PipelineConfig,
) -> Result<PipelineOutput, PipelineError> {
    let mut all_logs: Vec<Log> = Vec::new();
    let fallback_location = program.source_location.clone();
    let mut ir_ctx = IrCompileContext::new(config.options.clone(), config.sources.clone());

    prune_constant_branches(&mut program.main);
    for sub in &mut program.subroutines {
        prune_constant_branches(sub);
    }
    super::diamond_select::fold_simple_diamonds(program);
    super::gap::run_gap_passes(program);
    add_embedded_puya_lib(program);
    let optimize_result = puya_ir::optimize::optimize_program_ir(&mut ir_ctx, program, "ssa.opt");
    let stage_logs = drain_logs(&mut ir_ctx.logging);
    check_stage(
        optimize_result,
        stage_logs,
        &mut all_logs,
        fallback_location.clone(),
    )?;
    // Puya's MIR/IR optimizer inlines monomorphized helpers and folds
    // encode/decode pairs, which can make formerly distinct subroutines identical.
    // Re-run structural ICF before aggregate lowering so duplicate validators/codecs
    // created by inlining are folded to one copy.
    super::gap::fold_identical_subroutines(program);
    super::gap::merge_chained_selector_switches(program);

    if config.run_aggregate_lowering {
        if super::struct_box_fusion::fuse_box_struct_updates(program) {
            let result = puya_ir::optimize::optimize_program_ir(&mut ir_ctx, program, "ssa.opt");
            let stage_logs = drain_logs(&mut ir_ctx.logging);
            check_stage(result, stage_logs, &mut all_logs, fallback_location.clone())?;
        }
        // After inlining, `if box_len(key).exists { ... box_read(key) ... }`
        // shapes become visible in one function; fold them to a single box_get
        // whose value is carried across the existence branch (same error path,
        // no second lookup). Run after struct/box update fusion so the fusion
        // pass still sees the original high-level BoxRead/BoxWrite nodes.
        super::gap::fold_redundant_box_len_and_read(program);
        add_embedded_puya_lib(program);
        super::aggregate_cleanup::lower_unfused_aggregate_nodes(program);
        let result = puya_ir::builder::lower_aggregate_nodes_with_context(&mut ir_ctx, program);
        let stage_logs = drain_logs(&mut ir_ctx.logging);
        check_stage(result, stage_logs, &mut all_logs, fallback_location.clone())?;

        let result = puya_ir::optimize::optimize_program_ir(&mut ir_ctx, program, "ssa.array.opt");
        let stage_logs = drain_logs(&mut ir_ctx.logging);
        check_stage(result, stage_logs, &mut all_logs, fallback_location.clone())?;
        // Puya's optimizer inlines monomorphized ARC-4 validators/codecs and folds
        // encode/decode pairs, which can make previously distinct subroutines
        // structurally identical. Run ICF again after aggregate lowering/optimization
        // (before slot elimination/destructuring) to fold those duplicates.
        super::gap::fold_identical_subroutines(program);
        super::gap::merge_chained_selector_switches(program);
        super::gap::sink_guarded_byte_extracts(program);
    }

    if config.run_slot_elimination {
        let result = puya_ir::optimize::slot_elimination::slot_elimination(
            &mut ir_ctx,
            program,
            Some(&config.artifact_ref),
        );
        let stage_logs = drain_logs(&mut ir_ctx.logging);
        check_stage(result, stage_logs, &mut all_logs, fallback_location.clone())?;
        // Slot elimination can also remove type/slot differences between
        // monomorphized helpers; fold any newly identical subroutines before
        // destructuring (while the IR is still flat SSA).
        super::gap::fold_identical_subroutines(program);
    }

    let result = puya_ir::destructure::destructure_ssa(&mut ir_ctx, program);
    let stage_logs = drain_logs(&mut ir_ctx.logging);
    check_stage(result, stage_logs, &mut all_logs, fallback_location.clone())?;

    let run_mode = run_mode_for_program(program);
    let puya_validation_result =
        puya_ir::validation::validate_program(&mut ir_ctx, program, run_mode);
    let puya_validation_logs = drain_logs(&mut ir_ctx.logging);
    let puya_rs_logs: Vec<Log> = validate_puya_rs_program(program, run_mode)
        .into_iter()
        .map(|issue| {
            let mut log = issue.to_log();
            if log.location.is_none() {
                log.location = fallback_location.clone();
            }
            log
        })
        .collect();
    all_logs.extend(puya_rs_logs.iter().cloned());
    let covered_by_puya_rs = |log: &Log| -> bool {
        if log.level < LogLevel::Error {
            return false;
        }
        let is_state_key = log.message.starts_with("state key constant");
        let is_box_key = log.message.starts_with("box key constant");
        let is_mode = log.message.contains("only allowed in");
        puya_rs_logs.iter().any(|ours| {
            (is_state_key && ours.message.starts_with("state key constant"))
                || (is_box_key && ours.message.starts_with("box key constant"))
                || (is_mode && ours.message.contains("only allowed in"))
        })
    };
    let puya_validation_logs: Vec<Log> = puya_validation_logs
        .into_iter()
        .filter(|log| !covered_by_puya_rs(log))
        .collect();
    all_logs.extend(puya_validation_logs);
    if let Err(message) = puya_validation_result
        && first_error(&all_logs).is_none()
    {
        all_logs.push(Log::new(
            LogLevel::Error,
            message,
            fallback_location.clone(),
        ));
    }
    if let Some(log) = first_error(&all_logs) {
        return Err(PipelineError {
            message: log.message,
            location: log.location,
            logs: all_logs,
        });
    }

    let mut mir_ctx = ProgramMirContext::new(config.options.clone(), config.sources.clone());
    mir_ctx.logging.treat_warnings_as_errors = config.options.treat_warnings_as_errors;
    mir_ctx.logging.sources_by_path = Some(config.sources.clone());
    let mir_result = puya_mir::program_ir_to_mir(&mut mir_ctx, program);
    let mir_logs = drain_logs(&mut mir_ctx.logging);
    let mir_program = match mir_result {
        Ok(mir_program) => {
            if let Some(log) = first_error(&mir_logs) {
                all_logs.extend(mir_logs);
                return Err(PipelineError {
                    message: log.message,
                    location: log.location,
                    logs: all_logs,
                });
            }
            all_logs.extend(mir_logs);
            mir_program
        }
        Err(err) => {
            all_logs.extend(mir_logs.clone());
            if first_error(&mir_logs).is_none() {
                all_logs.push(Log::new(
                    LogLevel::Error,
                    err.msg.clone(),
                    err.location.clone().or_else(|| fallback_location.clone()),
                ));
            }
            let chosen = first_error(&mir_logs).unwrap_or(Log::new(
                LogLevel::Error,
                err.msg,
                err.location.or(fallback_location),
            ));
            return Err(PipelineError {
                message: chosen.message,
                location: chosen.location,
                logs: all_logs,
            });
        }
    };

    let mut teal_ctx = TealContext::new(config.options.clone(), config.sources.clone());
    teal_ctx.logging.treat_warnings_as_errors = config.options.treat_warnings_as_errors;
    teal_ctx.logging.sources_by_path = Some(config.sources.clone());
    let teal_result = puya_teal::mir_to_teal(&mut teal_ctx, &mir_program);
    let teal_logs = drain_logs(&mut teal_ctx.logging);
    let teal_program = match teal_result {
        Ok(teal_program) => {
            if let Some(log) = first_error(&teal_logs) {
                all_logs.extend(teal_logs);
                return Err(PipelineError {
                    message: log.message,
                    location: log.location,
                    logs: all_logs,
                });
            }
            all_logs.extend(teal_logs);
            teal_program
        }
        Err(err) => {
            all_logs.extend(teal_logs.clone());
            if first_error(&teal_logs).is_none() {
                all_logs.push(Log::new(
                    LogLevel::Error,
                    err.msg.clone(),
                    err.location.clone().or_else(|| fallback_location.clone()),
                ));
            }
            let chosen = first_error(&teal_logs).unwrap_or(Log::new(
                LogLevel::Error,
                err.msg,
                err.location.or(fallback_location),
            ));
            return Err(PipelineError {
                message: chosen.message,
                location: chosen.location,
                logs: all_logs,
            });
        }
    };

    let teal = match puya_teal::emit_teal(&teal_ctx, &teal_program, false) {
        Ok(teal) => teal,
        Err(err) => {
            all_logs.push(Log::new(
                LogLevel::Error,
                err.msg.clone(),
                err.location.clone().or_else(|| fallback_location.clone()),
            ));
            return Err(PipelineError {
                message: err.msg,
                location: err.location.or(fallback_location),
                logs: all_logs,
            });
        }
    };

    let compile_ctx = CompileContext::new(config.options.clone(), config.sources.clone());
    let assemble_result = assemble_program(
        &compile_ctx,
        &config.artifact_ref,
        &teal_program,
        config.template_constants.clone(),
        config.is_reference,
    );
    let (assembled, assemble_logging) = match assemble_result {
        Ok(result) => result,
        Err(err) => {
            all_logs.push(Log::new(
                LogLevel::Error,
                err.msg.clone(),
                err.location.clone().or_else(|| fallback_location.clone()),
            ));
            return Err(PipelineError {
                message: err.msg,
                location: err.location.or(fallback_location),
                logs: all_logs,
            });
        }
    };
    let assemble_logs = assemble_logging.logs;
    let assemble_error = first_error(&assemble_logs);
    all_logs.extend(assemble_logs);
    if let Some(log) = assemble_error {
        return Err(PipelineError {
            message: log.message,
            location: log.location,
            logs: all_logs,
        });
    }

    let template_variables = gather_template_variables(&teal_program);
    let source_map = sourcemap_v3_json_for_assembled(&assembled, config.teal_filename.as_deref());
    Ok(PipelineOutput {
        teal,
        teal_program,
        debug_info: assembled.debug_info.clone(),
        assembled,
        source_map,
        template_variables,
        logs: all_logs,
    })
}

/// Runs the pipeline and maps Puya logs/errors onto rustc diagnostics using `tcx`.
///
/// Returns `None` when any stage failed or emitted an error-level log.
pub fn run_pipeline_with_dcx(
    tcx: TyCtxt<'_>,
    program: &mut Program,
    config: PipelineConfig,
) -> Option<PipelineOutput> {
    match run_pipeline(program, config) {
        Ok(output) => {
            emit_logs_to_dcx(tcx, &output.logs);
            Some(output)
        }
        Err(err) => {
            emit_logs_to_dcx(tcx, &err.logs);
            if first_error(&err.logs).is_none() {
                let span = err
                    .location
                    .as_ref()
                    .and_then(|loc| span::source_location_to_span(tcx, loc))
                    .unwrap_or(DUMMY_SP);
                tcx.dcx().span_err(span, err.message);
            }
            None
        }
    }
}

fn emit_logs_to_dcx(tcx: TyCtxt<'_>, logs: &[Log]) {
    for log in logs {
        match log.level {
            LogLevel::Warning => {
                let span = log
                    .location
                    .as_ref()
                    .and_then(|loc| span::source_location_to_span(tcx, loc))
                    .unwrap_or(DUMMY_SP);
                tcx.dcx().span_warn(span, log.message.clone());
            }
            LogLevel::Error | LogLevel::Critical => {
                let span = log
                    .location
                    .as_ref()
                    .and_then(|loc| span::source_location_to_span(tcx, loc))
                    .unwrap_or(DUMMY_SP);
                tcx.dcx().span_err(span, log.message.clone());
            }
            LogLevel::NotSet | LogLevel::Debug | LogLevel::Info => {}
        }
    }
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Reassembles Puya ussemble `DebugInfo.mappings` into a PC-indexed mappings string
/// of exactly `bytecode_len` `;`-delimited entries.
///
/// `build_debug_info` truncates mappings at the last op start (so trailing op bytes and
/// autosalt padding must be restored with empty segments). When template variables are
/// unresolved, ussemble also shifts mapping PCs to start at the first non-constant-block
/// op (`op_pc_offset`); we restore absolute PC indexing by prefixing
/// `instruction_boundaries[op_pc_offset]` empty segments.
fn sourcemap_mappings(
    debug_info: &DebugInfo,
    instruction_boundaries: Option<&[usize]>,
    bytecode_len: usize,
) -> String {
    if bytecode_len == 0 {
        return String::new();
    }
    let prefix_len = if debug_info.op_pc_offset > 0 {
        let op_index = debug_info.op_pc_offset as usize;
        instruction_boundaries
            .and_then(|boundaries| boundaries.get(op_index).copied())
            .unwrap_or(op_index)
    } else {
        0
    };
    let raw_segments: Vec<&str> = if debug_info.mappings.is_empty() {
        Vec::new()
    } else {
        debug_info.mappings.split(';').collect()
    };
    let prefix_len = prefix_len.min(bytecode_len);
    let mut segments: Vec<&str> = Vec::with_capacity(bytecode_len);
    segments.resize(prefix_len, "");
    let remaining = bytecode_len - segments.len();
    let take = remaining.min(raw_segments.len());
    segments.extend_from_slice(&raw_segments[..take]);
    segments.resize(bytecode_len, "");
    segments.join(";")
}

fn encode_sourcemap_json(
    debug_info: &DebugInfo,
    teal_filename: Option<&str>,
    mappings: &str,
) -> String {
    let mut json = String::new();
    writeln!(json, "{{").unwrap();
    writeln!(json, "  \"version\": 3,").unwrap();
    if let Some(file) = teal_filename {
        writeln!(json, "  \"file\": \"{}\",", json_escape(file)).unwrap();
    }
    write!(json, "  \"sources\": [").unwrap();
    for (idx, source) in debug_info.sources.iter().enumerate() {
        if idx > 0 {
            write!(json, ", ").unwrap();
        }
        write!(json, "\"{}\"", json_escape(source)).unwrap();
    }
    writeln!(json, "],").unwrap();
    writeln!(json, "  \"names\": [],").unwrap();
    writeln!(json, "  \"mappings\": \"{}\"", json_escape(mappings)).unwrap();
    writeln!(json, "}}").unwrap();
    json
}

/// Formats Puya ussemble `DebugInfo` as the Algorand PC-indexed Source Map v3 JSON
/// expected by AlgoKit/algosdk (`version`, `file`, `sources`, `names`, `mappings`).
///
/// This compatibility entry point has no instruction boundaries available; it still
/// pads/truncates mappings to `bytecode_len`, and uses `op_pc_offset` as a fallback
/// prefix when a shifted debug info is supplied. Prefer
/// [`sourcemap_v3_json_with_boundaries`] or [`sourcemap_v3_json_for_assembled`].
pub fn sourcemap_v3_json(
    debug_info: &DebugInfo,
    teal_filename: Option<&str>,
    bytecode_len: usize,
) -> String {
    let mappings = sourcemap_mappings(debug_info, None, bytecode_len);
    encode_sourcemap_json(debug_info, teal_filename, &mappings)
}

/// Formats `DebugInfo` with explicit instruction boundaries so `op_pc_offset` can be
/// restored to the absolute PC of the first non-constant-block op.
pub fn sourcemap_v3_json_with_boundaries(
    debug_info: &DebugInfo,
    teal_filename: Option<&str>,
    bytecode_len: usize,
    instruction_boundaries: &[usize],
) -> String {
    let mappings = sourcemap_mappings(debug_info, Some(instruction_boundaries), bytecode_len);
    encode_sourcemap_json(debug_info, teal_filename, &mappings)
}

/// Formats an `AssembledProgram`'s debug info as Source Map v3 JSON with mappings
/// indexed by exact assembled bytecode PC.
pub fn sourcemap_v3_json_for_assembled(
    assembled: &AssembledProgram,
    teal_filename: Option<&str>,
) -> String {
    sourcemap_v3_json_with_boundaries(
        &assembled.debug_info,
        teal_filename,
        assembled.bytecode.len(),
        &assembled.instruction_boundaries,
    )
}

/// Convenience helper to assemble a TEAL program directly and return its assembled
/// artifacts and source map JSON.
pub fn assemble_teal_program(
    options: PuyaOptions,
    sources: SourceAnnotations,
    artifact_ref: &str,
    teal_program: &TealProgram,
    teal_filename: Option<&str>,
    template_constants: Option<OrderedMap<String, TemplateConstant>>,
    is_reference: bool,
) -> Result<PipelineOutput, PipelineError> {
    let compile_ctx = CompileContext::new(options, sources);
    let (assembled, logging) = assemble_program(
        &compile_ctx,
        artifact_ref,
        teal_program,
        template_constants,
        is_reference,
    )
    .map_err(|err| PipelineError {
        message: err.msg,
        location: err.location,
        logs: Vec::new(),
    })?;
    let teal_ctx = TealContext::new(
        compile_ctx.options.clone(),
        compile_ctx.sources_by_path.clone(),
    );
    let teal =
        puya_teal::emit_teal(&teal_ctx, teal_program, false).map_err(|err| PipelineError {
            message: err.msg,
            location: err.location,
            logs: logging.logs.clone(),
        })?;
    let template_variables = gather_template_variables(teal_program);
    let source_map = sourcemap_v3_json_for_assembled(&assembled, teal_filename);
    Ok(PipelineOutput {
        teal,
        teal_program: teal_program.clone(),
        debug_info: assembled.debug_info.clone(),
        assembled,
        source_map,
        template_variables,
        logs: logging.logs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use puya_common::{ProgramKind, SourceLocation};
    use puya_ir::models::{
        BasicBlock, IrNode, IrNodeKind, Register, SlotAllocation, SlotAllocationStrategy,
        Subroutine,
    };
    use puya_ir::types_::IrType;
    use puya_ir::{AVMOp, IrNode as PuyaIrNode};

    fn location(file: &str, line: u32, col: u32) -> Option<SourceLocation> {
        span::source_location_from_parts(
            Some(file.to_string()),
            line,
            line,
            0,
            Some(col),
            Some(col + 1),
        )
    }

    fn hand_built_program() -> Program {
        let uint64 = IrType::uint64();
        let loc = location("src/lib.rs", 12, 4);
        let mut block = BasicBlock::new(0, loc.clone());
        let a = Register::new("a", 0, uint64.clone(), loc.clone());
        let b = Register::new("b", 0, uint64.clone(), loc.clone());
        let sum = Register::new("sum", 0, uint64.clone(), loc.clone());
        block.ops.push(IrNode::new(
            loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![a.clone()],
                source: Box::new(IrNode::new(
                    loc.clone(),
                    IrNodeKind::UInt64Constant {
                        value: 10,
                        teal_alias: None,
                        ir_type: uint64.clone(),
                    },
                )),
            },
        ));
        block.ops.push(IrNode::new(
            loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![b.clone()],
                source: Box::new(IrNode::new(
                    loc.clone(),
                    IrNodeKind::UInt64Constant {
                        value: 32,
                        teal_alias: None,
                        ir_type: uint64.clone(),
                    },
                )),
            },
        ));
        let add = IrNode::intrinsic(
            loc.clone(),
            AVMOp::Add,
            vec![],
            vec![
                PuyaIrNode::new(None, IrNodeKind::Register(a.clone())),
                PuyaIrNode::new(None, IrNodeKind::Register(b.clone())),
            ],
            None,
            None,
        );
        block.ops.push(IrNode::new(
            loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![sum.clone()],
                source: Box::new(add),
            },
        ));
        block.terminator = Some(IrNode::new(
            loc.clone(),
            IrNodeKind::SubroutineReturn {
                result: vec![IrNode::new(None, IrNodeKind::Register(sum.clone()))],
            },
        ));
        let main = Subroutine::new(
            "main",
            "approval",
            loc.clone(),
            vec![],
            vec![uint64],
            vec![block],
            None,
        );
        Program {
            kind: ProgramKind::Approval,
            main,
            subroutines: vec![],
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: Some(true),
            source_location: loc,
        }
    }

    #[test]
    fn synthetic_program_runs_full_pipeline_to_teal_and_sourcemap() {
        let mut program = hand_built_program();
        let options = PuyaOptions {
            optimization_level: 2,
            target_avm_version: 11,
            ..PuyaOptions::default()
        };
        let config = PipelineConfig::new(options, SourceAnnotations::new(), "approval")
            .with_teal_filename(Some("demo.approval.teal".to_string()));
        let output = run_pipeline(&mut program, config).expect("pipeline succeeds");
        assert!(
            output.teal.starts_with("#pragma version 11\n"),
            "teal:\n{}",
            output.teal
        );
        assert!(output.teal.contains("#pragma autosalt true"));
        assert!(!output.assembled.bytecode.is_empty());
        assert!(output.source_map.contains("\"version\": 3"));
        assert!(
            output
                .source_map
                .contains("\"file\": \"demo.approval.teal\"")
        );
        assert!(output.source_map.contains("\"src/lib.rs\""));
        let mappings = extract_mappings(&output.source_map);
        assert_eq!(mappings.split(';').count(), output.assembled.bytecode.len());
        assert!(mappings.contains(returned_segment_marker(mappings)));
        let decoded = decode_pc_mappings(mappings).expect("valid VLQ");
        assert!(
            decoded
                .iter()
                .any(|&(_, src, line, col)| src == 0 && line == 12 && col == 4),
            "expected line 12:4 mapping, got {decoded:?}"
        );
    }

    fn extract_mappings(source_map: &str) -> &str {
        source_map
            .lines()
            .find(|line| line.trim_start().starts_with("\"mappings\":"))
            .and_then(|line| line.split('"').nth(3))
            .expect("mappings string")
    }

    fn uint64_const(value: u64, loc: Option<SourceLocation>) -> IrNode {
        IrNode::new(
            loc,
            IrNodeKind::UInt64Constant {
                value,
                teal_alias: None,
                ir_type: IrType::uint64(),
            },
        )
    }

    fn template_var_program() -> Program {
        let uint64 = IrType::uint64();
        let loc = location("src/lib.rs", 21, 3);
        let mut block = BasicBlock::new(0, loc.clone());
        block.terminator = Some(IrNode::new(
            loc.clone(),
            IrNodeKind::SubroutineReturn {
                result: vec![IrNode::new(
                    loc.clone(),
                    IrNodeKind::TemplateVar {
                        name: "TMPL_X".to_string(),
                        ir_type: uint64.clone(),
                    },
                )],
            },
        ));
        let main = Subroutine::new(
            "main",
            "approval",
            loc.clone(),
            vec![],
            vec![uint64],
            vec![block],
            None,
        );
        Program {
            kind: ProgramKind::Approval,
            main,
            subroutines: vec![],
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: Some(false),
            source_location: loc,
        }
    }

    #[test]
    fn build_puya_options_maps_puya_rs_defaults() {
        let options = build_puya_options(13);
        assert_eq!(
            options.optimization_level,
            crate::puya_backend::puya_opt_level()
        );
        if std::env::var_os("PUYA_OPT_LEVEL").is_none() {
            assert_eq!(options.optimization_level, 2);
        }
        assert_eq!(options.target_avm_version, 13);
        assert_eq!(options.debug_level, 1);
        assert!(!options.output_teal);
        assert!(!options.output_source_map);
        assert!(!options.output_assembly_report);
        assert!(!options.output_arc32);
        assert!(!options.output_arc56);
        assert!(!options.output_ssa_ir);
        assert!(!options.output_optimization_ir);
        assert!(!options.output_destructured_ir);
        assert!(!options.output_memory_ir);
        assert!(!options.output_bytecode);
        assert!(!options.output_teal_intermediates);
        assert!(!options.output_op_statistics);
        assert!(options.optimizations_override.is_empty());
    }

    #[test]
    fn sourcemap_json_pads_empty_mappings_and_escapes_fields() {
        let debug_info = DebugInfo {
            version: 3,
            sources: vec!["src/lib.rs".to_string()],
            mappings: String::new(),
            op_pc_offset: 0,
            pc_events: Default::default(),
        };
        let json = sourcemap_v3_json(&debug_info, None, 4);
        assert!(json.contains("\"version\": 3"));
        assert!(!json.contains("\"file\""));
        assert!(json.contains("\"sources\": [\"src/lib.rs\"]"));
        assert!(json.contains("\"names\": []"));
        let mappings = extract_mappings(&json);
        assert_eq!(mappings.split(';').count(), 4);
        assert!(decode_pc_mappings(mappings).expect("valid VLQ").is_empty());

        let json = sourcemap_v3_json(&debug_info, Some("a\"b\\c.teal"), 0);
        assert!(json.contains("\"file\": \"a\\\"b\\\\c.teal\""));
        assert_eq!(extract_mappings(&json), "");
    }

    #[test]
    fn sourcemap_json_restores_absolute_pcs_after_constant_block_offset() {
        let debug_info = DebugInfo {
            version: 3,
            sources: vec!["src/lib.rs".to_string()],
            // [0, 0, +1, 0] -> line 2 (0-based 1), col 0.
            mappings: "AACA".to_string(),
            op_pc_offset: 2,
            pc_events: Default::default(),
        };
        let json = sourcemap_v3_json_with_boundaries(
            &debug_info,
            Some("demo.approval.teal"),
            10,
            &[1, 4, 7, 9],
        );
        let mappings = extract_mappings(&json);
        assert_eq!(mappings.split(';').count(), 10);
        let decoded = decode_pc_mappings(mappings).expect("valid VLQ");
        assert_eq!(decoded, vec![(7, 0, 2, 0)]);

        let padded = sourcemap_v3_json_with_boundaries(
            &DebugInfo {
                mappings: String::new(),
                op_pc_offset: 1,
                ..debug_info
            },
            None,
            6,
            &[1, 5],
        );
        let padded_mappings = extract_mappings(&padded);
        assert_eq!(padded_mappings.split(';').count(), 6);
        assert!(
            decode_pc_mappings(padded_mappings)
                .expect("valid VLQ")
                .is_empty()
        );
    }

    #[test]
    fn template_var_program_sourcemap_restores_constant_block_offset() {
        let mut program = template_var_program();
        let options = PuyaOptions {
            optimization_level: 2,
            target_avm_version: 11,
            ..PuyaOptions::default()
        };
        let output = run_pipeline(
            &mut program,
            PipelineConfig::new(options, SourceAnnotations::new(), "approval")
                .with_teal_filename(Some("tmpl.approval.teal".to_string())),
        )
        .expect("pipeline succeeds");
        assert!(
            output.debug_info.op_pc_offset > 0,
            "expected a leading constant block offset, debug_info={:?}",
            output.debug_info
        );
        let mappings = extract_mappings(&output.source_map);
        assert_eq!(mappings.split(';').count(), output.assembled.bytecode.len());
        let prefix =
            output.assembled.instruction_boundaries[output.debug_info.op_pc_offset as usize];
        assert!(prefix > 1, "expected constant block bytes before ops");
        let decoded = decode_pc_mappings(mappings).expect("valid VLQ");
        assert!(!decoded.is_empty(), "expected mapped op locations");
        assert!(
            decoded.iter().all(|&(pc, ..)| pc >= prefix),
            "mappings must not shift before absolute PC {prefix}: {decoded:?}"
        );
        assert!(
            decoded
                .iter()
                .any(|&(_, src, line, col)| src == 0 && line == 21 && col == 3),
            "expected line 21:3 mapping, got {decoded:?}"
        );
    }

    #[test]
    fn pipeline_reports_state_key_validation_error_with_legacy_wording() {
        let bytes = IrType::bytes();
        let uint64 = IrType::uint64();
        let loc = location("src/lib.rs", 15, 5);
        let mut block = BasicBlock::new(0, loc.clone());
        let key = IrNode::new(
            None,
            IrNodeKind::BytesConstant {
                value: vec![b'k'; 65],
                encoding: puya_common::AvmBytesEncoding::Utf8,
                ir_type: bytes.clone(),
            },
        );
        let get = IrNode::intrinsic(
            loc.clone(),
            AVMOp::AppGlobalGet,
            vec![],
            vec![key],
            None,
            Some(vec![bytes.clone()]),
        );
        let value_reg = Register::new("value", 0, bytes.clone(), None);
        block.ops.push(IrNode::new(
            loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![value_reg.clone()],
                source: Box::new(get),
            },
        ));
        let len = IrNode::intrinsic(
            loc.clone(),
            AVMOp::Len,
            vec![],
            vec![IrNode::new(None, IrNodeKind::Register(value_reg))],
            None,
            Some(vec![uint64.clone()]),
        );
        let len_reg = Register::new("len", 0, uint64.clone(), None);
        block.ops.push(IrNode::new(
            loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![len_reg.clone()],
                source: Box::new(len),
            },
        ));
        block.terminator = Some(IrNode::new(
            loc.clone(),
            IrNodeKind::SubroutineReturn {
                result: vec![IrNode::new(None, IrNodeKind::Register(len_reg))],
            },
        ));
        let main = Subroutine::new(
            "main",
            "approval",
            loc.clone(),
            vec![],
            vec![uint64],
            vec![block],
            None,
        );
        let mut program = Program {
            kind: ProgramKind::Approval,
            main,
            subroutines: vec![],
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: Some(false),
            source_location: loc,
        };
        let options = PuyaOptions {
            optimization_level: 2,
            target_avm_version: 11,
            ..PuyaOptions::default()
        };
        let err = run_pipeline(
            &mut program,
            PipelineConfig::new(options, SourceAnnotations::new(), "approval"),
        )
        .expect_err("oversized state key must fail validation");
        assert!(
            err.message.contains("state key constant has length 65")
                && err.message.contains("exceeds 64-byte AVM limit"),
            "unexpected error: {err}"
        );
        assert_eq!(err.location.expect("location").line, 15);
    }

    fn division_by_zero_program() -> Program {
        let uint64 = IrType::uint64();
        let loc = location("src/lib.rs", 30, 1);
        let mut block = BasicBlock::new(0, loc.clone());
        let reg = Register::new("quotient", 0, uint64.clone(), loc.clone());
        let div = IrNode::intrinsic(
            loc.clone(),
            AVMOp::DivFloor,
            vec![],
            vec![uint64_const(10, loc.clone()), uint64_const(0, loc.clone())],
            None,
            None,
        );
        block.ops.push(IrNode::new(
            loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![reg.clone()],
                source: Box::new(div),
            },
        ));
        block.terminator = Some(IrNode::new(
            loc.clone(),
            IrNodeKind::SubroutineReturn {
                result: vec![IrNode::new(None, IrNodeKind::Register(reg))],
            },
        ));
        let main = Subroutine::new(
            "main",
            "approval",
            loc.clone(),
            vec![],
            vec![uint64],
            vec![block],
            None,
        );
        Program {
            kind: ProgramKind::Approval,
            main,
            subroutines: vec![],
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: Some(false),
            source_location: loc,
        }
    }

    fn deterministic_pipeline_config() -> PipelineConfig {
        let options = PuyaOptions {
            optimization_level: 2,
            target_avm_version: 11,
            ..PuyaOptions::default()
        };
        PipelineConfig::new(options, SourceAnnotations::new(), "approval")
            .with_teal_filename(Some("det.approval.teal".to_string()))
    }

    #[test]
    fn pipeline_stage_logs_are_drained_deterministically() {
        let mut first = division_by_zero_program();
        let first_output =
            run_pipeline(&mut first, deterministic_pipeline_config()).expect("pipeline succeeds");
        let mut second = division_by_zero_program();
        let second_output =
            run_pipeline(&mut second, deterministic_pipeline_config()).expect("pipeline succeeds");
        assert_eq!(first_output.logs, second_output.logs);
        assert_eq!(first_output.teal, second_output.teal);
        assert_eq!(first_output.source_map, second_output.source_map);
        let warning_count = first_output
            .logs
            .iter()
            .filter(|log| {
                log.level == LogLevel::Warning && log.message.contains("division by constant zero")
            })
            .count();
        assert_eq!(
            warning_count, 1,
            "expected exactly one drained division warning, logs={:?}",
            first_output.logs
        );
    }

    fn returned_segment_marker(mappings: &str) -> &str {
        // Ensure at least one non-empty segment exists.
        mappings
            .split(';')
            .find(|segment| !segment.is_empty())
            .expect("at least one mapping segment")
    }

    #[test]
    fn pipeline_reports_validation_log_with_source_location() {
        let uint64 = IrType::uint64();
        let bytes = IrType::bytes();
        let bad_loc = location("src/lib.rs", 7, 2);
        let mut block = BasicBlock::new(0, bad_loc.clone());
        let log_node = IrNode::intrinsic(
            bad_loc.clone(),
            AVMOp::Log,
            vec![],
            vec![IrNode::new(
                None,
                IrNodeKind::BytesConstant {
                    value: b"hi".to_vec(),
                    encoding: puya_common::AvmBytesEncoding::Utf8,
                    ir_type: bytes,
                },
            )],
            None,
            None,
        );
        block.ops.push(IrNode::new(
            bad_loc.clone(),
            IrNodeKind::Assignment {
                targets: vec![Register::new("unused", 0, uint64.clone(), None)],
                source: Box::new(log_node),
            },
        ));
        block.terminator = Some(IrNode::new(
            bad_loc.clone(),
            IrNodeKind::SubroutineReturn {
                result: vec![IrNode::new(
                    None,
                    IrNodeKind::UInt64Constant {
                        value: 1,
                        teal_alias: None,
                        ir_type: uint64.clone(),
                    },
                )],
            },
        ));
        let main = Subroutine::new(
            "main",
            "sig",
            bad_loc.clone(),
            vec![],
            vec![uint64],
            vec![block],
            None,
        );
        let mut program = Program {
            kind: ProgramKind::LogicSignature,
            main,
            subroutines: vec![],
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: Some(true),
            source_location: bad_loc,
        };
        let options = PuyaOptions {
            optimization_level: 2,
            target_avm_version: 11,
            ..PuyaOptions::default()
        };
        let err = run_pipeline(
            &mut program,
            PipelineConfig::new(options, SourceAnnotations::new(), "sig"),
        )
        .expect_err("log in logicsig must fail validation");
        assert!(
            err.message.contains("only allowed in smart contracts"),
            "unexpected error: {err}"
        );
        let location = err.location.expect("diagnostic location");
        assert_eq!(location.line, 7);
        assert!(err.logs.iter().any(|log| log.level >= LogLevel::Error));
    }

    #[test]
    fn pipeline_reports_unresolved_reference_template_var_error() {
        let mut program = template_var_program();
        let options = PuyaOptions {
            optimization_level: 2,
            target_avm_version: 11,
            ..PuyaOptions::default()
        };
        let err = run_pipeline(
            &mut program,
            PipelineConfig::new(options, SourceAnnotations::new(), "approval")
                .with_teal_filename(Some("tmpl.approval.teal".to_string()))
                .with_reference(true),
        )
        .expect_err("unresolved reference template var must fail assembly");
        assert!(
            err.message.contains("template variable not defined") || err.message.contains("TMPL_X"),
            "unexpected error: {err}"
        );
        assert!(err.logs.iter().any(|log| log.level >= LogLevel::Error));
    }

    #[test]
    fn autosalt_pragmas_and_program_kind_run_modes() {
        let mut approval = hand_built_program();
        assert_eq!(run_mode_for_program(&approval), RunMode::App);
        approval.avm_version = 13;
        approval.autosalt = Some(false);
        let options = PuyaOptions {
            optimization_level: 2,
            target_avm_version: 13,
            ..PuyaOptions::default()
        };
        let output = run_pipeline(
            &mut approval,
            PipelineConfig::new(options.clone(), SourceAnnotations::new(), "approval"),
        )
        .expect("pipeline succeeds");
        assert!(output.teal.starts_with("#pragma version 13\n"));
        assert!(output.teal.contains("#pragma autosalt false"));

        let mut lsig = hand_built_program();
        lsig.kind = ProgramKind::LogicSignature;
        lsig.autosalt = Some(false);
        assert_eq!(run_mode_for_program(&lsig), RunMode::Lsig);
        let output = run_pipeline(
            &mut lsig,
            PipelineConfig::new(options.clone(), SourceAnnotations::new(), "main"),
        )
        .expect("v11 logicsig with autosalt disabled succeeds");
        assert!(!output.teal.contains("#pragma autosalt"));

        let mut clear = hand_built_program();
        clear.kind = ProgramKind::ClearState;
        assert_eq!(run_mode_for_program(&clear), RunMode::App);
    }

    #[test]
    fn pipeline_reports_malformed_ssa_error_without_panicking() {
        let uint64 = IrType::uint64();
        let mut block = BasicBlock::new(0, None);
        block.terminator = Some(IrNode::new(
            None,
            IrNodeKind::SubroutineReturn {
                result: vec![IrNode::new(
                    None,
                    IrNodeKind::Register(Register::new("missing", 0, uint64.clone(), None)),
                )],
            },
        ));
        let main = Subroutine::new(
            "main",
            "main",
            None,
            vec![],
            vec![uint64],
            vec![block],
            None,
        );
        let mut program = Program {
            kind: ProgramKind::Approval,
            main,
            subroutines: vec![],
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: None,
            source_location: None,
        };
        let options = PuyaOptions {
            optimization_level: 2,
            target_avm_version: 11,
            ..PuyaOptions::default()
        };
        let err = run_pipeline(
            &mut program,
            PipelineConfig::new(options, SourceAnnotations::new(), "approval"),
        )
        .expect_err("undefined register must fail validation");
        assert!(
            err.message.contains("used but never defined")
                || err.message.contains("never defined")
                || err.message.contains("missing"),
            "unexpected error: {err}"
        );
    }

    fn decode_pc_mappings(mappings: &str) -> Result<Vec<(usize, usize, u32, u32)>, String> {
        fn b64_decode_digit(b: u8) -> Option<u8> {
            match b {
                b'A'..=b'Z' => Some(b - b'A'),
                b'a'..=b'z' => Some(b - b'a' + 26),
                b'0'..=b'9' => Some(b - b'0' + 52),
                b'+' => Some(62),
                b'/' => Some(63),
                _ => None,
            }
        }
        fn decode_vlq(input: &str) -> Result<Vec<i64>, String> {
            let mut out = Vec::new();
            let mut result: u64 = 0;
            let mut shift: u32 = 0;
            for ch in input.bytes() {
                let digit = b64_decode_digit(ch)
                    .ok_or_else(|| format!("invalid Base64-VLQ character `{}`", ch as char))?;
                let continuation = (digit & 0x20) != 0;
                let payload = u64::from(digit & 0x1f);
                if shift >= 64 {
                    return Err("VLQ integer overflow".to_string());
                }
                result |= payload << shift;
                shift += 5;
                if !continuation {
                    let is_neg = (result & 1) != 0;
                    let mag = (result >> 1) as i64;
                    out.push(if is_neg { -mag } else { mag });
                    result = 0;
                    shift = 0;
                }
            }
            if shift != 0 {
                return Err("truncated Base64-VLQ sequence".to_string());
            }
            Ok(out)
        }
        let mut entries = Vec::new();
        let mut cur_src: i64 = 0;
        let mut cur_line: i64 = 0;
        let mut cur_col: i64 = 0;
        for (pc, seg) in mappings.split(';').enumerate() {
            if seg.is_empty() {
                continue;
            }
            let vals = decode_vlq(seg)?;
            if vals.len() >= 4 {
                cur_src += vals[1];
                cur_line += vals[2];
                cur_col += vals[3];
                entries.push((pc, cur_src as usize, (cur_line + 1) as u32, cur_col as u32));
            }
        }
        Ok(entries)
    }
}
