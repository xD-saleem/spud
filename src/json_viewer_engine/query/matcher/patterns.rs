//! Query escaping and matching patterns for background search.

use crate::json_viewer_engine::CoreError;
use aho_corasick::{AhoCorasick, AhoCorasickBuilder, MatchKind};

fn json_escape(s: &str, ascii: bool, upper_hex: bool) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if ascii && !c.is_ascii() => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    if upper_hex {
                        out.push_str(&format!("\\u{unit:04X}"));
                    } else {
                        out.push_str(&format!("\\u{unit:04x}"));
                    }
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// The search patterns: raw, JSON-escaped, ASCII-escaped (deduplicated).
pub fn patterns_for(text: &str) -> Vec<Vec<u8>> {
    // The hex digits of an ASCII escape may be lower- or uppercase.
    let mut v: Vec<Vec<u8>> = vec![
        text.as_bytes().to_vec(),
        json_escape(text, false, false).into_bytes(),
        json_escape(text, true, false).into_bytes(),
        json_escape(text, true, true).into_bytes(),
    ];
    v.retain(|p| !p.is_empty());
    v.sort();
    v.dedup();
    v
}

pub(super) fn build(pats: &[Vec<u8>], case_insensitive: bool) -> Result<AhoCorasick, CoreError> {
    AhoCorasickBuilder::new()
        .ascii_case_insensitive(case_insensitive)
        // Overlapping matches: makes the result independent of block and sub-slice boundaries.
        .match_kind(MatchKind::Standard)
        .build(pats)
        .map_err(|e| CoreError::Internal(e.to_string()))
}
