//! Source Map v3 (Base64-VLQ) emitter linking AVM bytecode PCs to Rust source spans
//! for the AlgoKit AVM Debugger and `algosdk.SourceMap`.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::emit::emit_teal_with_pc_spans;
use crate::ir::{SourceSpan, TealProgram};

const B64_ENCODE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes a single signed integer using standard Source Map v3 Base64-VLQ.
pub fn encode_vlq(value: i64, out: &mut String) {
    let mut vlq: u64 = if value < 0 {
        (value.unsigned_abs() << 1) | 1
    } else {
        (value as u64) << 1
    };

    loop {
        let mut digit = (vlq & 0x1f) as u8;
        vlq >>= 5;
        if vlq != 0 {
            digit |= 0x20;
        }
        out.push(B64_ENCODE[digit as usize] as char);
        if vlq == 0 {
            break;
        }
    }
}

/// Decodes a single Base64-VLQ segment (zero or more signed integers).
pub fn decode_vlq(input: &str) -> Result<Vec<i64>, String> {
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
            let val = if is_neg { -mag } else { mag };
            out.push(val);
            result = 0;
            shift = 0;
        }
    }

    if shift != 0 {
        return Err("truncated Base64-VLQ sequence".to_string());
    }

    Ok(out)
}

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

/// Emits `(teal_assembly, sourcemap_v3_json)` for `program`.
///
/// The emitted Source Map v3 JSON follows the Algorand AVM PC-mapping convention used by
/// `algod` (`/v2/teal/compile?sourcemap=true`), `algosdk.SourceMap`, and the AlgoKit AVM
/// Debugger: each `;`-delimited entry in `mappings` corresponds to an assembled bytecode
/// PC offset (`0..program_len`), carrying 4 Base64-VLQ deltas `[0, srcIdx, line0, col0]`
/// for every spanned instruction's starting PC.
pub fn emit_teal_with_sourcemap(
    program: &TealProgram,
    teal_filename: Option<&str>,
) -> (String, String) {
    let (teal, (total_bytes, pc_spans)) = emit_teal_with_pc_spans(program);

    let mut sources: Vec<String> = Vec::new();
    let mut source_to_idx: HashMap<&str, usize> = HashMap::new();
    let mut pc_map: HashMap<usize, &SourceSpan> = HashMap::with_capacity(pc_spans.len());

    for (pc, span) in &pc_spans {
        if !source_to_idx.contains_key(span.file.as_str()) {
            let idx = sources.len();
            sources.push(span.file.clone());
            source_to_idx.insert(span.file.as_str(), idx);
        }
        pc_map.insert(*pc, span);
    }

    let mut mappings = String::new();
    let mut prev_src: i64 = 0;
    let mut prev_line: i64 = 0;
    let mut prev_col: i64 = 0;

    for pc in 0..total_bytes {
        if pc > 0 {
            mappings.push(';');
        }
        if let Some(span) = pc_map.get(&pc) {
            let src_idx = source_to_idx[span.file.as_str()] as i64;
            let line0 = i64::from(span.line.saturating_sub(1));
            let col0 = i64::from(span.col);

            encode_vlq(0, &mut mappings);
            encode_vlq(src_idx - prev_src, &mut mappings);
            encode_vlq(line0 - prev_line, &mut mappings);
            encode_vlq(col0 - prev_col, &mut mappings);

            prev_src = src_idx;
            prev_line = line0;
            prev_col = col0;
        }
    }

    let mut json = String::new();
    writeln!(json, "{{").unwrap();
    writeln!(json, "  \"version\": 3,").unwrap();
    if let Some(file) = teal_filename {
        writeln!(json, "  \"file\": \"{}\",", json_escape(file)).unwrap();
    }
    write!(json, "  \"sources\": [").unwrap();
    for (i, src) in sources.iter().enumerate() {
        if i > 0 {
            write!(json, ", ").unwrap();
        }
        write!(json, "\"{}\"", json_escape(src)).unwrap();
    }
    writeln!(json, "],").unwrap();
    writeln!(json, "  \"names\": [],").unwrap();
    writeln!(json, "  \"mappings\": \"{}\"", json_escape(&mappings)).unwrap();
    writeln!(json, "}}").unwrap();

    (teal, json)
}

/// Decodes a PC-indexed Source Map v3 `mappings` string back into
/// `(pc, source_idx, line_1based, col_0based)` entries.
pub fn decode_pc_mappings(mappings: &str) -> Result<Vec<(usize, usize, u32, u32)>, String> {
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

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{TealBlock, TealFn, TealInst, TealOp, estimate_bytecode_size};

    #[test]
    fn encodes_and_decodes_standard_vlq_vectors() {
        let cases = [
            (0i64, "A"),
            (1, "C"),
            (-1, "D"),
            (15, "e"),
            (16, "gB"),
            (-16, "hB"),
            (1234, "ktC"),
            (-1234, "ltC"),
        ];

        for (val, expected) in cases {
            let mut enc = String::new();
            encode_vlq(val, &mut enc);
            assert_eq!(enc, expected, "encode_vlq({val})");
            let dec = decode_vlq(&enc).expect("decode_vlq");
            assert_eq!(dec, vec![val], "decode_vlq({enc})");
        }
    }

    #[test]
    fn emits_pc_indexed_sourcemap_v3_and_round_trips_exact_pcs() {
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.insts.push(TealInst {
            op: TealOp::PushInt(10), // 2 bytes
            span: Some(SourceSpan {
                file: "src/lib.rs".to_string(),
                line: 12,
                col: 4,
            }),
            comment: None,
        });
        bb0.insts.push(TealInst {
            op: TealOp::PushInt(32), // 2 bytes
            span: Some(SourceSpan {
                file: "src/lib.rs".to_string(),
                line: 12,
                col: 9,
            }),
            comment: None,
        });
        bb0.insts.push(TealInst {
            op: TealOp::Add, // 1 byte
            span: Some(SourceSpan {
                file: "src/lib.rs".to_string(),
                line: 12,
                col: 7,
            }),
            comment: None,
        });
        bb0.insts.push(TealInst {
            op: TealOp::RetSub, // 1 byte
            span: Some(SourceSpan {
                file: "src/helper.rs".to_string(),
                line: 3,
                col: 0,
            }),
            comment: None,
        });

        let program = TealProgram::new(
            "approval",
            vec![TealFn {
                name: "approval".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![bb0],
            }],
        );

        let (teal, map_json) = emit_teal_with_sourcemap(&program, Some("demo.approval.teal"));
        assert!(teal.contains("pushint 10"));
        assert!(map_json.contains("\"version\": 3"));
        assert!(map_json.contains("\"file\": \"demo.approval.teal\""));
        assert!(map_json.contains("\"sources\": [\"src/lib.rs\", \"src/helper.rs\"]"));

        // Extract mappings string from JSON.
        let mappings_line = map_json
            .lines()
            .find(|l| l.trim_start().starts_with("\"mappings\":"))
            .expect("mappings field");
        let mappings = mappings_line
            .split('"')
            .nth(3)
            .expect("mappings value");

        // Total ';'-delimited entries must equal exact bytecode size (direct top-level entry
        // because `approval` has 0 args and 0 locals):
        // version(1) + pushint10(2) + pushint32(2) + add(1) + return(1) = 7
        let total = estimate_bytecode_size(&program);
        assert_eq!(total, 7);
        assert_eq!(mappings.split(';').count(), total);

        let decoded = decode_pc_mappings(mappings).expect("decode pc mappings");
        assert_eq!(
            decoded,
            vec![
                (1, 0, 12, 4), // pushint 10 at PC 1
                (3, 0, 12, 9), // pushint 32 at PC 3
                (5, 0, 12, 7), // + at PC 5
                (6, 1, 3, 0),  // return at PC 6
            ]
        );
    }
}
