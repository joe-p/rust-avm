//! Negative ARC-4 validation tests: compile a LogicSig fixture that invokes the strict
//! arc4 decoders/validators and execute the emitted TEAL on valid and malformed inputs
//! with a small test-local AVM interpreter. Truncated fixed fields, out-of-bounds or
//! non-monotonic dynamic tails, gaps, and extra trailing bytes must all trap.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn backend_path() -> PathBuf {
    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend_dir = PathBuf::from(cargo_puya)
        .parent()
        .expect("profile dir")
        .to_path_buf();
    let lib_name = if cfg!(target_os = "macos") {
        "librustc_codegen_puya.dylib"
    } else if cfg!(target_os = "windows") {
        "rustc_codegen_puya.dll"
    } else {
        "librustc_codegen_puya.so"
    };
    let backend = backend_dir.join(lib_name);
    assert!(
        backend.exists(),
        "expected codegen backend at {} — run `cargo build` first",
        backend.display()
    );
    backend
}

fn invalidate_crate_cache(target_dir: &Path, crate_name: &str) {
    let profile_dir = target_dir.join("puya-unknown-unknown/release");
    let _ = fs::remove_dir_all(profile_dir.join("build").join(crate_name));
    for ext in [
        "approval.teal",
        "approval.teal.map",
        "clear.teal",
        "clear.teal.map",
        "lsig.teal",
        "lsig.teal.map",
        "arc56.json",
    ] {
        let _ = fs::remove_file(profile_dir.join(format!("{crate_name}.{ext}")));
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

fn compile_validation_fixture() -> String {
    const CRATE_NAME: &str = "arc4_validation_negative";
    let root = workspace_root();
    let fixture_src = root
        .join("tests/fixtures")
        .join(format!("{CRATE_NAME}.rs"));
    let lib_rs = fs::read_to_string(&fixture_src)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", fixture_src.display()));

    let fixture_dir = root.join("target/test-fixtures").join(CRATE_NAME);
    let src_dir = fixture_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create fixture src dir");
    let macros_path = root.join("crates/puya-macros");
    let sdk_path = root.join("crates/puya-sdk");
    let cargo_toml = format!(
        r#"[package]
name = "{CRATE_NAME}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
puya-macros = {{ path = "{}" }}
puya-sdk = {{ path = "{}" }}

[workspace]
"#,
        macros_path.display(),
        sdk_path.display(),
    );
    let manifest_path = fixture_dir.join("Cargo.toml");
    if fs::read_to_string(&manifest_path).ok().as_deref() != Some(cargo_toml.as_str()) {
        fs::write(&manifest_path, cargo_toml).expect("write fixture Cargo.toml");
    }
    let lib_path = src_dir.join("lib.rs");
    if fs::read_to_string(&lib_path).ok().as_deref() != Some(lib_rs.as_str()) {
        fs::write(&lib_path, lib_rs).expect("write fixture src/lib.rs");
    }

    let cargo_puya = env!("CARGO_BIN_EXE_cargo-puya");
    let backend = backend_path();
    let shared_target_dir = root.join("target/puya-snapshot-target");
    let out_dir = root.join("target/test-out").join(CRATE_NAME);
    let _ = fs::remove_dir_all(&out_dir);
    invalidate_crate_cache(&shared_target_dir, CRATE_NAME);

    let output = Command::new(cargo_puya)
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .args(["build", "--offline", "--manifest-path"])
        .arg(&manifest_path)
        .arg("--backend")
        .arg(&backend)
        .arg("--out-dir")
        .arg(&out_dir)
        .output()
        .expect("invoke cargo-puya");
    assert!(
        output.status.success(),
        "cargo-puya build failed for `{CRATE_NAME}`:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let out_path = out_dir.join(format!("{CRATE_NAME}.lsig.teal"));
    if let Ok(teal) = fs::read_to_string(&out_path) {
        return teal;
    }
    let profile_path = shared_target_dir
        .join("puya-unknown-unknown/release")
        .join(format!("{CRATE_NAME}.lsig.teal"));
    fs::read_to_string(&profile_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", profile_path.display()))
}

// ---------------------------------------------------------------------------
// Minimal AVM interpreter for the emitted LogicSig validation programs.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Val {
    U(u64),
    B(Vec<u8>),
}

struct Instr {
    op: String,
    args: Vec<String>,
}

struct Program {
    instrs: Vec<Instr>,
    labels: HashMap<String, usize>,
    ints: Vec<u64>,
    bytes: Vec<Vec<u8>>,
}

fn parse_byte_literal(tok: &str) -> Result<Vec<u8>, String> {
    if tok == "\"\"" {
        return Ok(Vec::new());
    }
    if let Some(hex) = tok.strip_prefix("0x") {
        if hex.len() % 2 != 0 {
            return Err(format!("odd-length hex literal {tok}"));
        }
        let mut out = Vec::with_capacity(hex.len() / 2);
        for pair in hex.as_bytes().as_chunks::<2>().0 {
            let s = std::str::from_utf8(pair).map_err(|_| format!("bad hex {tok}"))?;
            out.push(u8::from_str_radix(s, 16).map_err(|_| format!("bad hex {tok}"))?);
        }
        return Ok(out);
    }
    Err(format!("unsupported byte literal {tok}"))
}

fn parse_program(teal: &str) -> Result<Program, String> {
    let mut prog = Program {
        instrs: Vec::new(),
        labels: HashMap::new(),
        ints: Vec::new(),
        bytes: Vec::new(),
    };
    for raw in teal.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(label) = line.strip_suffix(':') {
            prog.labels
                .insert(label.trim().to_string(), prog.instrs.len());
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(op) = parts.next() else {
            continue;
        };
        let args: Vec<String> = parts.map(str::to_string).collect();
        match op {
            "intcblock" => {
                prog.ints = args
                    .iter()
                    .map(|a| a.parse::<u64>().map_err(|_| format!("bad intc {a}")))
                    .collect::<Result<_, _>>()?;
            }
            "bytecblock" => {
                prog.bytes = args
                    .iter()
                    .map(|a| parse_byte_literal(a))
                    .collect::<Result<_, _>>()?;
            }
            _ => prog.instrs.push(Instr {
                op: op.to_string(),
                args,
            }),
        }
    }
    Ok(prog)
}

fn pop_val(stack: &mut Vec<Val>) -> Result<Val, String> {
    stack.pop().ok_or_else(|| "stack underflow".to_string())
}

fn pop_u(stack: &mut Vec<Val>) -> Result<u64, String> {
    match pop_val(stack)? {
        Val::U(v) => Ok(v),
        other => Err(format!("expected uint, got {other:?}")),
    }
}

fn pop_b(stack: &mut Vec<Val>) -> Result<Vec<u8>, String> {
    match pop_val(stack)? {
        Val::B(v) => Ok(v),
        other => Err(format!("expected bytes, got {other:?}")),
    }
}

fn label_target(prog: &Program, ins: &Instr) -> Result<usize, String> {
    let name = ins
        .args
        .first()
        .ok_or_else(|| format!("missing branch label for {}", ins.op))?;
    prog.labels
        .get(name)
        .copied()
        .ok_or_else(|| format!("unknown label {name}"))
}

fn run_program(teal: &str, args: [&[u8]; 2]) -> Result<u64, String> {
    let prog = parse_program(teal)?;
    let mut stack: Vec<Val> = Vec::new();
    struct Frame {
        ret_pc: usize,
        base: usize,
        nargs: usize,
        nreturns: usize,
    }
    let mut frames: Vec<Frame> = Vec::new();
    let mut pc = *prog.labels.get("main").unwrap_or(&0);
    let mut steps = 0usize;
    loop {
        if pc >= prog.instrs.len() {
            return Err("fell off program end".to_string());
        }
        steps += 1;
        if steps > 200_000 {
            return Err("step limit exceeded".to_string());
        }
        let ins = &prog.instrs[pc];
        pc += 1;
        let op = ins.op.as_str();

        if let Some(idx) = op.strip_prefix("arg_") {
            let i: usize = idx.parse().map_err(|_| format!("bad {op}"))?;
            stack.push(Val::B(args[i].to_vec()));
            continue;
        }
        if let Some(idx) = op.strip_prefix("intc_") {
            let i: usize = idx.parse().map_err(|_| format!("bad {op}"))?;
            stack.push(Val::U(
                *prog
                    .ints
                    .get(i)
                    .ok_or_else(|| format!("intc_{i} out of range"))?,
            ));
            continue;
        }
        if let Some(idx) = op.strip_prefix("bytec_") {
            let i: usize = idx.parse().map_err(|_| format!("bad {op}"))?;
            stack.push(Val::B(
                prog.bytes
                    .get(i)
                    .ok_or_else(|| format!("bytec_{i} out of range"))?
                    .clone(),
            ));
            continue;
        }

        match op {
            "arg" => {
                let i: usize = ins.args[0].parse().map_err(|_| "bad arg")?;
                stack.push(Val::B(args[i].to_vec()));
            }
            "intc" => {
                let i: usize = ins.args[0].parse().map_err(|_| "bad intc")?;
                stack.push(Val::U(
                    *prog.ints.get(i).ok_or_else(|| "intc out of range".to_string())?,
                ));
            }
            "bytec" => {
                let i: usize = ins.args[0].parse().map_err(|_| "bad bytec")?;
                stack.push(Val::B(
                    prog.bytes
                        .get(i)
                        .ok_or_else(|| "bytec out of range".to_string())?
                        .clone(),
                ));
            }
            "pushint" => {
                let v: u64 = ins.args[0].parse().map_err(|_| "bad pushint")?;
                stack.push(Val::U(v));
            }
            "pushbytes" => {
                stack.push(Val::B(parse_byte_literal(&ins.args[0])?));
            }
            "b" => {
                pc = label_target(&prog, ins)?;
            }
            "bz" => {
                if pop_u(&mut stack)? == 0 {
                    pc = label_target(&prog, ins)?;
                }
            }
            "bnz" => {
                if pop_u(&mut stack)? != 0 {
                    pc = label_target(&prog, ins)?;
                }
            }
            "assert" => {
                if pop_u(&mut stack)? == 0 {
                    return Err("assert failed".to_string());
                }
            }
            "err" => return Err("err opcode".to_string()),
            "btoi" => {
                let b = pop_b(&mut stack)?;
                if b.len() > 8 {
                    return Err("btoi overflow".to_string());
                }
                let mut v = 0u64;
                for byte in b {
                    v = (v << 8) | u64::from(byte);
                }
                stack.push(Val::U(v));
            }
            "itob" => {
                let v = pop_u(&mut stack)?;
                stack.push(Val::B(v.to_be_bytes().to_vec()));
            }
            "len" => {
                let b = pop_b(&mut stack)?;
                stack.push(Val::U(b.len() as u64));
            }
            "dup" => {
                let top = stack.last().ok_or_else(|| "dup underflow".to_string())?.clone();
                stack.push(top);
            }
            "dup2" => {
                if stack.len() < 2 {
                    return Err("dup2 underflow".to_string());
                }
                let a = stack[stack.len() - 2].clone();
                let b = stack[stack.len() - 1].clone();
                stack.push(a);
                stack.push(b);
            }
            "dupn" => {
                let n: usize = ins.args[0].parse().map_err(|_| "bad dupn")?;
                let top = stack
                    .last()
                    .ok_or_else(|| "dupn underflow".to_string())?
                    .clone();
                for _ in 0..n {
                    stack.push(top.clone());
                }
            }
            "pop" => {
                pop_val(&mut stack)?;
            }
            "popn" => {
                let n: usize = ins.args[0].parse().map_err(|_| "bad popn")?;
                for _ in 0..n {
                    pop_val(&mut stack)?;
                }
            }
            "swap" => {
                if stack.len() < 2 {
                    return Err("swap underflow".to_string());
                }
                let len = stack.len();
                stack.swap(len - 1, len - 2);
            }
            "dig" => {
                let n: usize = ins.args[0].parse().map_err(|_| "bad dig")?;
                if stack.len() <= n {
                    return Err("dig underflow".to_string());
                }
                let v = stack[stack.len() - 1 - n].clone();
                stack.push(v);
            }
            "uncover" => {
                let n: usize = ins.args[0].parse().map_err(|_| "bad uncover")?;
                if n != 0 {
                    if stack.len() <= n {
                        return Err("uncover underflow".to_string());
                    }
                    let v = stack.remove(stack.len() - 1 - n);
                    stack.push(v);
                }
            }
            "cover" | "bury" => {
                let n: usize = ins.args[0].parse().map_err(|_| "bad cover/bury")?;
                let v = pop_val(&mut stack)?;
                if n > stack.len() {
                    return Err("cover/bury underflow".to_string());
                }
                let idx = stack.len() - n;
                stack.insert(idx, v);
            }
            "!" => {
                let v = pop_u(&mut stack)?;
                stack.push(Val::U(u64::from(v == 0)));
            }
            "==" => {
                let b = pop_val(&mut stack)?;
                let a = pop_val(&mut stack)?;
                let eq = match (a, b) {
                    (Val::U(a), Val::U(b)) => a == b,
                    (Val::B(a), Val::B(b)) => a == b,
                    _ => return Err("type mismatch in ==".to_string()),
                };
                stack.push(Val::U(u64::from(eq)));
            }
            "!=" => {
                let b = pop_val(&mut stack)?;
                let a = pop_val(&mut stack)?;
                let ne = match (a, b) {
                    (Val::U(a), Val::U(b)) => a != b,
                    (Val::B(a), Val::B(b)) => a != b,
                    _ => return Err("type mismatch in !=".to_string()),
                };
                stack.push(Val::U(u64::from(ne)));
            }
            "<" | "<=" | ">" | ">=" => {
                let b = pop_u(&mut stack)?;
                let a = pop_u(&mut stack)?;
                let res = match op {
                    "<" => a < b,
                    "<=" => a <= b,
                    ">" => a > b,
                    _ => a >= b,
                };
                stack.push(Val::U(u64::from(res)));
            }
            "&" | "|" | "^" => {
                let b = pop_u(&mut stack)?;
                let a = pop_u(&mut stack)?;
                let res = match op {
                    "&" => a & b,
                    "|" => a | b,
                    _ => a ^ b,
                };
                stack.push(Val::U(res));
            }
            "+" => {
                let b = pop_u(&mut stack)?;
                let a = pop_u(&mut stack)?;
                stack.push(Val::U(a.wrapping_add(b)));
            }
            "-" => {
                let b = pop_u(&mut stack)?;
                let a = pop_u(&mut stack)?;
                stack.push(Val::U(a.checked_sub(b).ok_or("underflow -".to_string())?));
            }
            "*" => {
                let b = pop_u(&mut stack)?;
                let a = pop_u(&mut stack)?;
                stack.push(Val::U(a.wrapping_mul(b)));
            }
            "/" => {
                let b = pop_u(&mut stack)?;
                let a = pop_u(&mut stack)?;
                stack.push(Val::U(a.checked_div(b).ok_or("div by zero".to_string())?));
            }
            "%" => {
                let b = pop_u(&mut stack)?;
                let a = pop_u(&mut stack)?;
                stack.push(Val::U(a.checked_rem(b).ok_or("mod by zero".to_string())?));
            }
            "concat" => {
                let mut b = pop_b(&mut stack)?;
                let mut a = pop_b(&mut stack)?;
                a.append(&mut b);
                stack.push(Val::B(a));
            }
            "extract_uint16" | "extract_uint32" | "extract_uint64" => {
                let width: u64 = match op {
                    "extract_uint16" => 2,
                    "extract_uint32" => 4,
                    _ => 8,
                };
                let off = pop_u(&mut stack)?;
                let b = pop_b(&mut stack)?;
                let end = off
                    .checked_add(width)
                    .filter(|&e| e <= b.len() as u64)
                    .ok_or_else(|| format!("{op} out of bounds"))?;
                let slice = &b[off as usize..end as usize];
                let mut v = 0u64;
                for byte in slice {
                    v = (v << 8) | u64::from(*byte);
                }
                stack.push(Val::U(v));
            }
            "extract" => {
                let start: u64 = ins.args[0].parse().map_err(|_| "bad extract start")?;
                let len: u64 = ins.args[1].parse().map_err(|_| "bad extract len")?;
                let b = pop_b(&mut stack)?;
                let blen = b.len() as u64;
                if len == 0 {
                    if start > blen {
                        return Err("extract out of bounds".to_string());
                    }
                    stack.push(Val::B(b[start as usize..].to_vec()));
                } else {
                    let end = start
                        .checked_add(len)
                        .filter(|&e| e <= blen)
                        .ok_or_else(|| "extract out of bounds".to_string())?;
                    stack.push(Val::B(b[start as usize..end as usize].to_vec()));
                }
            }
            "substring3" => {
                let end = pop_u(&mut stack)?;
                let start = pop_u(&mut stack)?;
                let b = pop_b(&mut stack)?;
                let blen = b.len() as u64;
                if start > end || end > blen || start > blen {
                    return Err(format!(
                        "substring3 trap start={start} end={end} len={blen}"
                    ));
                }
                stack.push(Val::B(b[start as usize..end as usize].to_vec()));
            }
            "getbyte" => {
                let idx = pop_u(&mut stack)?;
                let b = pop_b(&mut stack)?;
                if idx >= b.len() as u64 {
                    return Err("getbyte out of bounds".to_string());
                }
                stack.push(Val::U(u64::from(b[idx as usize])));
            }
            "getbit" => {
                let idx = pop_u(&mut stack)?;
                let b = pop_b(&mut stack)?;
                if idx >= (b.len() as u64) * 8 {
                    return Err("getbit out of bounds".to_string());
                }
                let byte = b[(idx / 8) as usize];
                let bit = 7 - (idx % 8);
                stack.push(Val::U(u64::from((byte >> bit) & 1)));
            }
            "select" => {
                // AVM `select`: ..., A, B, C -> B if C != 0 else A.
                let cond = pop_u(&mut stack)?;
                let when_true = pop_val(&mut stack)?;
                let when_false = pop_val(&mut stack)?;
                stack.push(if cond != 0 { when_true } else { when_false });
            }
            "callsub" => {
                frames.push(Frame {
                    ret_pc: pc,
                    base: 0,
                    nargs: 0,
                    nreturns: 0,
                });
                pc = label_target(&prog, ins)?;
            }
            "proto" => {
                let nargs: usize = ins.args[0].parse().map_err(|_| "bad proto args")?;
                let nreturns: usize = ins.args[1].parse().map_err(|_| "bad proto returns")?;
                let frame = frames
                    .last_mut()
                    .ok_or_else(|| "proto without callsub".to_string())?;
                frame.base = stack
                    .len()
                    .checked_sub(nargs)
                    .ok_or_else(|| "proto arg underflow".to_string())?;
                frame.nargs = nargs;
                frame.nreturns = nreturns;
            }
            "retsub" => {
                let frame = frames
                    .pop()
                    .ok_or_else(|| "retsub without callsub".to_string())?;
                let keep = if frame.nreturns == 0 {
                    0
                } else {
                    if stack.len() < frame.nreturns {
                        return Err("retsub return underflow".to_string());
                    }
                    stack.len() - frame.nreturns
                };
                let returns: Vec<Val> = stack.drain(keep..).collect();
                stack.truncate(frame.base);
                stack.extend(returns);
                pc = frame.ret_pc;
            }
            "frame_dig" => {
                let n: i64 = ins.args[0].parse().map_err(|_| "bad frame_dig")?;
                let frame = frames
                    .last()
                    .ok_or_else(|| "frame_dig without frame".to_string())?;
                let idx = frame.base as i64 + frame.nargs as i64 + n;
                if idx < 0 || idx as usize >= stack.len() {
                    return Err(format!("frame_dig out of bounds idx={idx}"));
                }
                let v = stack[idx as usize].clone();
                stack.push(v);
            }
            "frame_bury" => {
                let n: i64 = ins.args[0].parse().map_err(|_| "bad frame_bury")?;
                let v = pop_val(&mut stack)?;
                let frame = frames
                    .last()
                    .ok_or_else(|| "frame_bury without frame".to_string())?;
                let idx = frame.base as i64 + frame.nargs as i64 + n;
                if idx < 0 || idx as usize >= stack.len() {
                    return Err(format!("frame_bury out of bounds idx={idx}"));
                }
                stack[idx as usize] = v;
            }
            "return" => {
                return pop_u(&mut stack);
            }
            other => return Err(format!("unsupported opcode {other}")),
        }
    }
}

fn mode_arg(mode: u64) -> [u8; 8] {
    mode.to_be_bytes()
}

fn accept(teal: &str, mode: u64, input: &[u8], label: &str) {
    let m = mode_arg(mode);
    match run_program(teal, [&m, input]) {
        Ok(1) => {}
        Ok(other) => panic!("`{label}` (mode {mode}) returned {other}, expected 1"),
        Err(e) => panic!("valid `{label}` (mode {mode}) trapped: {e}"),
    }
}

fn reject(teal: &str, mode: u64, input: &[u8], label: &str) {
    let m = mode_arg(mode);
    if let Ok(v) = run_program(teal, [&m, input]) {
        panic!("malformed `{label}` (mode {mode}) unexpectedly returned {v}");
    }
}

fn u16b(v: u16) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn dyn_bytes(payload: &[u8]) -> Vec<u8> {
    let mut out = u16b(payload.len() as u16);
    out.extend_from_slice(payload);
    out
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

#[test]
fn malformed_arc4_inputs_still_trap() {
    let teal = compile_validation_fixture();

    // Mode 0: fixed struct { u64, uint8 } (9 bytes total).
    let fixed_valid = cat(&[&[0u8; 8], &[0x07]]);
    accept(&teal, 0, &fixed_valid, "fixed struct");
    reject(&teal, 0, &fixed_valid[..8], "truncated fixed head");
    reject(&teal, 0, &cat(&[&fixed_valid, &[0]]), "extra trailing byte on fixed struct");

    // Modes 1/2: dynamic struct { u64, byte[], uint8, string } (head len 13).
    let b_enc = dyn_bytes(b"hi");
    let d_enc = dyn_bytes(b"yo");
    let b_off = 13u16;
    let d_off = (13 + b_enc.len()) as u16;
    let head = cat(&[&[0u8; 8], &u16b(b_off), &[0x03], &u16b(d_off)]);
    let dyn_valid = cat(&[&head, &b_enc, &d_enc]);
    accept(&teal, 1, &dyn_valid, "dynamic struct decode");
    accept(&teal, 2, &dyn_valid, "dynamic struct validate");
    for mode in [1u64, 2] {
        let mstr = if mode == 1 { "decode" } else { "validate" };
        reject(&teal, mode, &dyn_valid[..12], &format!("dynamic struct {mstr} truncated head"));
        reject(&teal, mode, &head, &format!("dynamic struct {mstr} truncated dynamic tail"));
        reject(
            &teal,
            mode,
            &cat(&[&dyn_valid, &[0]]),
            &format!("dynamic struct {mstr} extra trailing byte"),
        );
        // OOB tail offset: second tail end > total_len traps in substring3.
        let oob_d = cat(&[&head[..11], &u16b(255), &b_enc, &d_enc]);
        reject(&teal, mode, &oob_d, &format!("dynamic struct {mstr} OOB tail"));
        // Non-monotonic tails: second offset < first start traps in substring3.
        let nonmono = cat(&[&head[..11], &u16b(12), &b_enc, &d_enc]);
        reject(&teal, mode, &nonmono, &format!("dynamic struct {mstr} non-monotonic tail"));
        // Gap: first dynamic offset != expected HEAD_LEN traps in contiguity assert.
        let gap = cat(&[&head[..8], &u16b(14), &head[10..11], &u16b(14 + b_enc.len() as u16), &b_enc, &d_enc]);
        reject(&teal, mode, &gap, &format!("dynamic struct {mstr} non-contiguous tail"));
        // Truncated tail offsets pointing at empty data traps decoding the empty element.
        let empty_tail = cat(&[&head[..11], &u16b(13)]);
        reject(&teal, mode, &empty_tail, &format!("dynamic struct {mstr} empty tail slice"));
    }

    // Mode 3: Array<DynamicBytes> (2 elements).
    let e0 = dyn_bytes(b"ab");
    let e1 = dyn_bytes(b"cde");
    let off1 = (4 + e0.len()) as u16;
    let arr_head = cat(&[&u16b(2), &u16b(4), &u16b(off1)]);
    let arr_valid = cat(&[&arr_head, &e0, &e1]);
    accept(&teal, 3, &arr_valid, "dynamic array");
    reject(&teal, 3, &[0], "dynamic array truncated count prefix");
    reject(&teal, 3, &u16b(2), "dynamic array truncated head");
    reject(&teal, 3, &cat(&[&u16b(0), &[0]]), "dynamic array zero count non-empty body");
    reject(&teal, 3, &cat(&[&u16b(2), &u16b(4), &u16b(999), &e0, &e1]), "dynamic array OOB tail");
    reject(&teal, 3, &cat(&[&u16b(2), &u16b(4), &u16b(2), &e0, &e1]), "dynamic array non-monotonic tail");
    reject(&teal, 3, &cat(&[&u16b(2), &u16b(5), &u16b(5 + off1), &e0, &e1]), "dynamic array gap tail");
    reject(&teal, 3, &cat(&[&arr_valid, &[0]]), "dynamic array extra trailing byte");

    // Mode 4: FixedArray<String, 2>.
    let s0 = dyn_bytes(b"x");
    let s1 = dyn_bytes(b"yz");
    let fa_off1 = (4 + s0.len()) as u16;
    let fa_valid = cat(&[&cat(&[&u16b(4), &u16b(fa_off1)]), &s0, &s1]);
    accept(&teal, 4, &fa_valid, "fixed array of dynamic elements");
    reject(&teal, 4, &fa_valid[..3], "fixed array truncated head");
    reject(&teal, 4, &[], "fixed array empty");
    reject(&teal, 4, &cat(&[&u16b(4), &u16b(999), &s0, &s1]), "fixed array OOB tail");
    reject(&teal, 4, &cat(&[&u16b(4), &u16b(2), &s0, &s1]), "fixed array non-monotonic tail");
    reject(&teal, 4, &cat(&[&u16b(5), &u16b(5 + fa_off1), &s0, &s1]), "fixed array gap tail");
    reject(&teal, 4, &cat(&[&fa_valid, &[0]]), "fixed array extra trailing byte");

    // Mode 5: static tuple (u64, UInt8), 9 bytes.
    accept(&teal, 5, &fixed_valid, "static tuple");
    reject(&teal, 5, &fixed_valid[..8], "static tuple truncated");
    reject(&teal, 5, &cat(&[&fixed_valid, &[0]]), "static tuple extra trailing byte");

    // Mode 6: standalone Bool (1 byte).
    accept(&teal, 6, &[0x00], "bool false");
    accept(&teal, 6, &[0x80], "bool true");
    reject(&teal, 6, &[], "bool truncated");
    reject(&teal, 6, &[0x00, 0x00], "bool extra trailing byte");

    // Mode 7: struct { uint8, Bool } (2 bytes).
    accept(&teal, 7, &[0x01, 0x80], "fixed bool struct");
    reject(&teal, 7, &[0x01], "fixed bool struct truncated");
    reject(&teal, 7, &[0x01, 0x80, 0x00], "fixed bool struct extra trailing byte");

    // Verify the redundant per-field `UInt64` length checks are gone from the strict
    // struct decode path (the outer head/total length check and extract3 guard it).
    assert!(
        !teal.contains("    len\n    pushint 8\n    ==\n    assert\n"),
        "unexpected per-field UInt64 length assert remains:\n{teal}"
    );
}
