//! Content sniffing and JSON / NDJSON format detection.

use crate::json_viewer_engine::{
    Format,
    syntax::value_window::{NoBig, Stop, parse_value},
};

/// File content kind based on the first bytes. Only looks at the given prefix (≤ 8 KiB).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// UTF-8 / ASCII text (with or without a UTF-8 BOM).
    Text,
    Utf16Le,
    Utf16Be,
    /// NUL bytes or many control characters: not text.
    Binary,
}

pub fn sniff_content(prefix: &[u8]) -> Content {
    let sample = &prefix[..prefix.len().min(8192)];
    match sample {
        [0xFF, 0xFE, ..] => return Content::Utf16Le,
        [0xFE, 0xFF, ..] => return Content::Utf16Be,
        _ => {}
    }
    let nul_count = sample.iter().filter(|&&byte| byte == 0).count();
    if nul_count > 0 {
        return detect_utf16(sample, nul_count);
    }
    let controls = sample
        .iter()
        .filter(|&&byte| byte < 0x20 && !matches!(byte, b'\t' | b'\n' | b'\r' | 0x0C))
        .count();
    if sample.len() >= 64 && controls * 10 > sample.len() {
        Content::Binary
    } else {
        Content::Text
    }
}

fn detect_utf16(sample: &[u8], nul_count: usize) -> Content {
    // UTF-16 without BOM: the NULs are almost all at even or almost all at odd positions.
    let even_nuls = sample.iter().step_by(2).filter(|&&b| b == 0).count();
    let odd_nuls = nul_count - even_nuls;
    let pairs = sample.len() / 2;
    if pairs > 0 && odd_nuls * 10 >= pairs * 4 && even_nuls * 20 < pairs {
        Content::Utf16Le
    } else if pairs > 0 && even_nuls * 10 >= pairs * 4 && odd_nuls * 20 < pairs {
        Content::Utf16Be
    } else {
        Content::Binary
    }
}

/// NDJSON detection: by extension, otherwise a line end + another value after the first value.
pub fn detect_format(prefix: &[u8], extension: Option<&str>) -> Format {
    if extension.is_some_and(|ext| {
        ["ndjson", "jsonl", "ldjson"]
            .iter()
            .any(|name| ext.eq_ignore_ascii_case(name))
    }) {
        return Format::Ndjson;
    }
    // Skip the UTF-8 BOM.
    let prefix = prefix
        .strip_prefix(&crate::json_viewer_engine::indexing::catalog::BOM[..])
        .unwrap_or(prefix);
    let start = prefix
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        .unwrap_or(prefix.len());
    let budget = u32::try_from(prefix.len()).unwrap_or(u32::MAX);
    let tape = parse_value(prefix, start as u64, budget, &NoBig);
    if tape.stop != Stop::Complete || tape.error.is_some() {
        return Format::Json;
    }
    let rest = prefix
        .get(usize::try_from(tape.end).unwrap_or(prefix.len())..)
        .unwrap_or(&[]);
    let mut saw_newline = false;
    for &b in rest {
        match b {
            b'\n' => saw_newline = true,
            b' ' | b'\t' | b'\r' => {}
            _ => {
                return if saw_newline {
                    Format::Ndjson
                } else {
                    Format::Json
                };
            }
        }
    }
    Format::Json
}
