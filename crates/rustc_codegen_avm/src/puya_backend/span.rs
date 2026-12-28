//! rustc `Span` -> `puya_common::SourceLocation` conversion.
//!
//! Puya's `SourceLocation` stores an optional file path, 1-based start/end lines and
//! optional 0-based character columns. We keep the *remapped* source path (for example
//! `src/lib.rs` below `--remap-path-prefix`) so emitted source maps point at stable,
//! crate-relative Rust sources rather than host build directories.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use puya_common::{normalize_path, SourceLocation};
use rustc_middle::ty::TyCtxt;
use rustc_span::{BytePos, Pos, RelativeBytePos, Span};

/// Constructs a `SourceLocation` from already-extracted pieces.
///
/// This deliberately accepts relative/remapped paths (Puya's `SourceLocation::new`
/// rejects relative paths), because the source-map writer consumes the remapped path
/// string directly.
pub fn source_location_from_parts(
    file: Option<String>,
    line: u32,
    end_line: u32,
    comment_lines: u32,
    column: Option<u32>,
    end_column: Option<u32>,
) -> Option<SourceLocation> {
    if line == 0 {
        return None;
    }
    let end_line = end_line.max(line);
    let end_column = match end_column {
        Some(end_column) => {
            if end_line == line {
                Some(end_column.max(column.unwrap_or(0)))
            } else {
                Some(end_column)
            }
        }
        None => None,
    };
    Some(SourceLocation {
        file: file.map(PathBuf::from),
        line,
        end_line,
        comment_lines,
        column,
        end_column,
    })
}

/// Converts a rustc `Span` into a Puya `SourceLocation`.
///
/// Uses the remapped filename (`prefer_remapped_unconditionally`) and records the
/// end line/column from `span.hi()`.
pub fn span_to_source_location(tcx: TyCtxt<'_>, span: Span) -> Option<SourceLocation> {
    if span.is_dummy() {
        return None;
    }
    let sm = tcx.sess.source_map();
    let lo = sm.lookup_char_pos(span.lo());
    let hi = sm.lookup_char_pos(span.hi());
    let file = lo.file.name.prefer_remapped_unconditionally().to_string();
    let line = (lo.line as u32).max(1);
    let end_line = (hi.line as u32).max(line);
    let column = Some(lo.col.0 as u32);
    let end_column = if hi.line == lo.line {
        Some((hi.col.0 as u32).max(lo.col.0 as u32))
    } else {
        Some(hi.col.0 as u32)
    };
    source_location_from_parts(Some(file), line, end_line, 0, column, end_column)
}

/// Returns the remapped source path string for `span`, if it is not a dummy span.
pub fn span_remapped_file(tcx: TyCtxt<'_>, span: Span) -> Option<String> {
    if span.is_dummy() {
        return None;
    }
    let sm = tcx.sess.source_map();
    let loc = sm.lookup_char_pos(span.lo());
    Some(loc.file.name.prefer_remapped_unconditionally().to_string())
}

fn file_matches(sf: &rustc_span::SourceFile, want: &str) -> bool {
    let remapped = sf.name.prefer_remapped_unconditionally().to_string();
    if normalize_path(Path::new(&remapped)) == want {
        return true;
    }
    let local = sf.name.prefer_local_unconditionally().to_string();
    normalize_path(Path::new(&local)) == want
}

fn line_byte_offset(
    sf: &rustc_span::SourceFile,
    line_idx: usize,
    column: u32,
) -> Option<u32> {
    let line_start = sf.lines().get(line_idx)?.to_u32();
    let line_text = sf.get_line(line_idx);
    let byte_in_line = match line_text {
        Some(text) => text
            .chars()
            .take(column as usize)
            .map(char::len_utf8)
            .sum::<usize>() as u32,
        None => column,
    };
    Some(line_start.saturating_add(byte_in_line))
}

/// Maps a Puya `SourceLocation` back to a rustc `Span` for diagnostics.
///
/// Returns `None` when no matching source file/line is loaded in the session source map.
pub fn source_location_to_span(tcx: TyCtxt<'_>, location: &SourceLocation) -> Option<Span> {
    let file = location.file.as_ref()?;
    let want = normalize_path(file);
    let sm = tcx.sess.source_map();
    let mut matched: Option<Span> = None;
    for sf in sm.files().iter() {
        if !file_matches(sf, &want) {
            continue;
        }
        let line_count = sf.lines().len();
        if line_count == 0 {
            continue;
        }
        let start_line = (location.line.saturating_sub(1) as usize).min(line_count - 1);
        let end_line = (location.end_line.saturating_sub(1) as usize)
            .max(start_line)
            .min(line_count - 1);
        let start_col = location.column.unwrap_or(0);
        let end_col = location.end_column.unwrap_or(u32::MAX);
        let start_rel = line_byte_offset(sf, start_line, start_col)?;
        let end_rel = line_byte_offset(sf, end_line, end_col).unwrap_or(start_rel);
        let lo = sf.absolute_position(RelativeBytePos::from_u32(start_rel));
        let hi = sf.absolute_position(RelativeBytePos::from_u32(end_rel.max(start_rel)));
        let span = Span::with_root_ctxt(lo, hi.max(lo + BytePos(1)));
        matched = Some(span);
        break;
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_relative_remapped_location_with_end_position() {
        let loc = source_location_from_parts(
            Some("src/lib.rs".to_string()),
            12,
            14,
            0,
            Some(4),
            Some(9),
        )
        .expect("location");
        assert_eq!(loc.file, Some(PathBuf::from("src/lib.rs")));
        assert_eq!(loc.line, 12);
        assert_eq!(loc.end_line, 14);
        assert_eq!(loc.column, Some(4));
        assert_eq!(loc.end_column, Some(9));
    }

    #[test]
    fn end_line_is_clamped_to_start_line() {
        let loc = source_location_from_parts(
            Some("src/lib.rs".to_string()),
            7,
            2,
            0,
            Some(2),
            Some(1),
        )
        .expect("location");
        assert_eq!(loc.end_line, 7);
        assert_eq!(loc.end_column, Some(2));
    }

    #[test]
    fn zero_line_is_rejected() {
        assert!(source_location_from_parts(Some("src/lib.rs".to_string()), 0, 0, 0, None, None).is_none());
    }
}
