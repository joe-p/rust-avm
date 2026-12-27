//! Identical Code Folding (ICF) pass for `avm-teal-ir`.
//!
//! Canonicalizes lowered subroutines (normalizing internal basic-block labels and
//! self-recursive calls), merges structurally identical monomorphized copies (e.g.
//! `AppId` vs. `AssetId` helpers or identical `Packable::to_bytes` stubs), and rewrites
//! all `callsub` targets iteratively until a fixed point is reached.

use std::collections::HashMap;

use crate::ir::{TealFn, TealOp, TealProgram};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum CanonTarget {
    Local(usize),
    External(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum CanonOp {
    Branch(CanonTarget),
    BranchZero(CanonTarget),
    BranchNonZero(CanonTarget),
    Switch(Vec<CanonTarget>),
    Match(Vec<CanonTarget>),
    SelfCall,
    CallSub(String),
    Op(TealOp),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CanonFn {
    args: u8,
    returns: u8,
    locals: u8,
    blocks: Vec<Vec<CanonOp>>,
}

fn canonicalize_fn(func: &TealFn) -> CanonFn {
    let label_to_idx: HashMap<&str, usize> = func
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.label.as_str(), i))
        .collect();

    let map_target = |lbl: &str| -> CanonTarget {
        match label_to_idx.get(lbl) {
            Some(&idx) => CanonTarget::Local(idx),
            None => CanonTarget::External(lbl.to_string()),
        }
    };

    let mut blocks = Vec::with_capacity(func.blocks.len());
    for block in &func.blocks {
        let mut ops = Vec::with_capacity(block.insts.len());
        for inst in &block.insts {
            let canon = match &inst.op {
                TealOp::Comment(_) => continue,
                TealOp::Branch(l) => CanonOp::Branch(map_target(l)),
                TealOp::BranchZero(l) => CanonOp::BranchZero(map_target(l)),
                TealOp::BranchNonZero(l) => CanonOp::BranchNonZero(map_target(l)),
                TealOp::Switch(ls) => {
                    CanonOp::Switch(ls.iter().map(|l| map_target(l)).collect())
                }
                TealOp::Match(ls) => {
                    CanonOp::Match(ls.iter().map(|l| map_target(l)).collect())
                }
                TealOp::CallSub(target) => {
                    if target == &func.name {
                        CanonOp::SelfCall
                    } else {
                        CanonOp::CallSub(target.clone())
                    }
                }
                other => CanonOp::Op(other.clone()),
            };
            ops.push(canon);
        }
        blocks.push(ops);
    }

    CanonFn {
        args: func.args,
        returns: func.returns,
        locals: func.locals,
        blocks,
    }
}

/// Folds identical subroutines in `program` to a single canonical copy and rewrites all
/// `CallSub` references, repeating to a fixed point so transitive callers also fold.
///
/// Returns the total number of duplicate subroutines eliminated.
pub fn fold_identical_functions(program: &mut TealProgram) -> usize {
    let mut total_folded = 0;

    loop {
        if program.functions.len() < 2 {
            break;
        }

        let mut groups: HashMap<CanonFn, Vec<usize>> = HashMap::new();
        let mut group_order: Vec<CanonFn> = Vec::new();

        for (idx, func) in program.functions.iter().enumerate() {
            let key = canonicalize_fn(func);
            if !groups.contains_key(&key) {
                group_order.push(key.clone());
            }
            groups.entry(key).or_default().push(idx);
        }

        let mut redirects: HashMap<String, String> = HashMap::new();
        let mut remove = vec![false; program.functions.len()];

        for key in group_order {
            let indices = &groups[&key];
            if indices.len() < 2 {
                continue;
            }

            // Always preserve `program.entry` if it is part of the group; otherwise pick
            // the earliest function in program order for deterministic output.
            let survivor_idx = indices
                .iter()
                .copied()
                .find(|&i| program.functions[i].name == program.entry)
                .unwrap_or(indices[0]);
            let survivor_name = program.functions[survivor_idx].name.clone();

            for &dup_idx in indices {
                if dup_idx == survivor_idx {
                    continue;
                }
                let dup_name = program.functions[dup_idx].name.clone();
                redirects.insert(dup_name, survivor_name.clone());
                remove[dup_idx] = true;
            }
        }

        if redirects.is_empty() {
            break;
        }

        total_folded += redirects.len();

        let mut idx = 0;
        program.functions.retain(|_| {
            let keep = !remove[idx];
            idx += 1;
            keep
        });

        for func in &mut program.functions {
            for block in &mut func.blocks {
                for inst in &mut block.insts {
                    if let TealOp::CallSub(target) = &mut inst.op
                        && let Some(canon_name) = redirects.get(target.as_str())
                    {
                        *target = canon_name.clone();
                    }
                }
            }
        }
    }

    total_folded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::TealBlock;

    fn make_helper(name: &str, callee: Option<&str>) -> TealFn {
        let mut bb0 = TealBlock::new(format!("{name}_bb0"));
        bb0.push(TealOp::FrameDig(-1));
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::Add);
        if let Some(c) = callee {
            bb0.push(TealOp::CallSub(c.to_string()));
        }
        bb0.push(TealOp::RetSub);
        TealFn {
            name: name.to_string(),
            args: 1,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        }
    }

    #[test]
    fn folds_identical_leaf_and_transitive_callers() {
        let mut entry_bb = TealBlock::new("approval_bb0");
        entry_bb.push(TealOp::PushInt(10));
        entry_bb.push(TealOp::CallSub("wrap_asset_0".to_string()));
        entry_bb.push(TealOp::PushInt(20));
        entry_bb.push(TealOp::CallSub("wrap_app_1".to_string()));
        entry_bb.push(TealOp::Add);
        entry_bb.push(TealOp::RetSub);

        let entry = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![entry_bb],
        };

        // wrap_asset_0 -> leaf_asset_2, wrap_app_1 -> leaf_app_3.
        // Iteration 1 folds leaf_app_3 -> leaf_asset_2; iteration 2 folds wrap_app_1 -> wrap_asset_0!
        let mut program = TealProgram::new(
            "approval",
            vec![
                entry,
                make_helper("wrap_asset_0", Some("leaf_asset_2")),
                make_helper("wrap_app_1", Some("leaf_app_3")),
                make_helper("leaf_asset_2", None),
                make_helper("leaf_app_3", None),
            ],
        );

        let folded = fold_identical_functions(&mut program);
        assert_eq!(folded, 2);
        let names: Vec<&str> = program.functions.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["approval", "wrap_asset_0", "leaf_asset_2"]);

        // Verify both calls in approval now point to `wrap_asset_0`.
        let calls: Vec<&str> = program.functions[0].blocks[0]
            .insts
            .iter()
            .filter_map(|i| match &i.op {
                TealOp::CallSub(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(calls, vec!["wrap_asset_0", "wrap_asset_0"]);
    }

    #[test]
    fn folds_identical_self_recursive_functions() {
        let make_rec = |name: &str| {
            let mut bb0 = TealBlock::new(format!("{name}_bb0"));
            bb0.push(TealOp::FrameDig(-1));
            bb0.push(TealOp::BranchZero(format!("{name}_bb1")));
            bb0.push(TealOp::FrameDig(-1));
            bb0.push(TealOp::PushInt(1));
            bb0.push(TealOp::Sub);
            bb0.push(TealOp::CallSub(name.to_string()));
            bb0.push(TealOp::RetSub);

            let mut bb1 = TealBlock::new(format!("{name}_bb1"));
            bb1.push(TealOp::PushInt(1));
            bb1.push(TealOp::RetSub);

            TealFn {
                name: name.to_string(),
                args: 1,
                returns: 1,
                locals: 0,
                blocks: vec![bb0, bb1],
            }
        };

        let mut entry_bb = TealBlock::new("approval_bb0");
        entry_bb.push(TealOp::PushInt(5));
        entry_bb.push(TealOp::CallSub("rec_a".to_string()));
        entry_bb.push(TealOp::PushInt(6));
        entry_bb.push(TealOp::CallSub("rec_b".to_string()));
        entry_bb.push(TealOp::Add);
        entry_bb.push(TealOp::RetSub);

        let mut program = TealProgram::new(
            "approval",
            vec![
                TealFn {
                    name: "approval".to_string(),
                    args: 0,
                    returns: 1,
                    locals: 0,
                    blocks: vec![entry_bb],
                },
                make_rec("rec_a"),
                make_rec("rec_b"),
            ],
        );

        assert_eq!(fold_identical_functions(&mut program), 1);
        assert_eq!(program.functions.len(), 2);
        assert_eq!(program.functions[1].name, "rec_a");
    }
}
