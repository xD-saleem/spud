//! Background search: sequential `read` in large blocks (the working set doesn't grow,
//! HDD-friendly), with rayon-parallel aho-corasick within a block (SIMD Teddy / memmem
//! prefilter).
//!
//! The needle is searched in several forms, since the file may contain any of them:
//! raw (also matching structure like `"email":`), JSON-string-escaped (`"` → `\"`), and
//! ASCII-escaped (`é` → `\u00e9`, e.g. the default of Python's `json.dumps`).
//!
//! A [`Scope`] other than `All` is applied in the worker, before the stored-hit cap and the
//! count (ARCHITECTURE.md §8). It needs the string structure, which comes without parsing: in
//! valid JSON a backslash occurs only inside strings, so a `"` preceded by an even run of
//! backslashes is a string delimiter, and the in-string state at any byte is the parity of the
//! delimiters before it. Each block finds its delimiters in parallel; the parity at the block
//! start is carried over from the previous block.

use crate::json_viewer_engine::indexing::catalog::open_sequential;
use crate::json_viewer_engine::syntax::diagnostics::CoreError;
use crate::json_viewer_engine::syntax::scanner::{BLOCK as WORD, EscapeScanner, classify_strings};
use aho_corasick::AhoCorasick;

mod patterns;
use crossbeam_channel::{Receiver, unbounded};
use patterns::build;
pub use patterns::patterns_for;
use rayon::prelude::*;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Where a hit must lie.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    /// Anywhere, structure included.
    #[default]
    All,
    /// Inside an object key.
    Keys,
    /// Inside a value: a string that is not a key, or a number / `true` / `false` / `null`.
    Values,
    /// `"key": value` members: [`SearchQuery::text`] is the whole key (exact match) and `value`
    /// is searched inside the member's scalar value (string, number, literal). One hit per
    /// member, at the first occurrence. An empty `value` matches any value (the hit is the key);
    /// an empty key makes it a [`Scope::Values`] search for `value`.
    Pair { value: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    /// ASCII case-insensitive (does not fold accented letters).
    pub case_insensitive: bool,
    pub scope: Scope,
}

impl SearchQuery {
    /// The text a hit points at: the value of a [`Scope::Pair`] search if it has one.
    pub fn hit_text(&self) -> &str {
        match &self.scope {
            Scope::Pair { value } if !value.is_empty() => value,
            _ => &self.text,
        }
    }

    fn filter(&self) -> Filter {
        match &self.scope {
            Scope::All => Filter::All,
            Scope::Keys => Filter::Role(Role::Key),
            Scope::Values => Filter::Role(Role::Value),
            Scope::Pair { value } if value.is_empty() => Filter::ExactKey(patterns_for(&self.text)),
            Scope::Pair { .. } if self.text.is_empty() => Filter::Role(Role::Value),
            Scope::Pair { .. } => Filter::Pair(patterns_for(&self.text)),
        }
    }
}

#[derive(Debug)]
pub enum SearchEvent {
    /// New hits (absolute offsets, ascending).
    Hits(Vec<u64>),
    Progress {
        scanned: u64,
    },
    Done {
        total: u64,
        elapsed: Duration,
    },
    Failed(String),
}

const BLOCK: usize = 8 * 1024 * 1024;
const SUB: usize = 1024 * 1024;
/// Bytes kept before the unexamined part of a block in a scoped search: the key of a value that
/// starts after the block boundary is looked up backwards in them.
const HISTORY: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Key,
    Value,
}

enum Filter {
    All,
    /// Inside a key / inside a value.
    Role(Role),
    /// The hit is a whole key equal to one of these forms.
    ExactKey(Vec<Vec<u8>>),
    /// The hit is inside the scalar value of a member whose key is one of these forms.
    Pair(Vec<Vec<u8>>),
}

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// A byte of a number or a literal (`true`, `false`, `null`).
fn is_scalar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.')
}

/// Is `data[i]` preceded by an odd run of backslashes? `carry`: the same for `data[0]`.
fn escaped(data: &[u8], i: usize, carry: bool) -> bool {
    let run = data
        .get(..i)
        .map_or(0, |d| d.iter().rev().take_while(|&&b| b == b'\\').count());
    (run % 2 == 1) ^ (run == i && carry)
}

/// String structure of one block, simdjson stage 1 on 64-byte words: bit `i` of `delim[w]` /
/// `newline[w]` = byte `64w + i` is a string delimiter / a `\n`; `inside[w]`: in a string at the
/// word's first byte. A raw `\n` cannot be inside a valid JSON string, so it ends any string: a
/// broken line (e.g. a truncated NDJSON record) does not invert the rest of the file.
struct Strings {
    /// The parallel chunks as built (not concatenated: that copy cost more than building them).
    parts: Vec<Part>,
    /// In a string at each part's first byte.
    entry: Vec<bool>,
    chunk_words: usize,
}

/// Words per parallel chunk (256 KiB).
const CHUNK_WORDS: usize = 4 * 1024;

fn parity(x: u64) -> bool {
    x.count_ones() % 2 == 1
}

/// The bits below bit `b`.
fn below(b: usize) -> u64 {
    if b >= WORD { !0 } else { (1u64 << b) - 1 }
}

/// One chunk of [`Strings::build`]: per word the state relative to the chunk entry
/// (`anchored`: fixed by a `\n` in the chunk, else the parity since the entry).
struct Part {
    delim: Vec<u64>,
    newline: Vec<u64>,
    rel: Vec<(bool, bool)>,
    end: (bool, bool),
}

impl Strings {
    /// `inside0` / `escaped0`: the state at `data[0]`.
    fn build(data: &[u8], inside0: bool, escaped0: bool) -> Self {
        Self::build_with(data, inside0, escaped0, CHUNK_WORDS)
    }

    fn build_with(data: &[u8], inside0: bool, escaped0: bool, chunk_words: usize) -> Self {
        // One word more than needed, so a lookup at `data.len()` works too.
        let words = data.len() / WORD + 1;
        let chunks: Vec<usize> = (0..words.div_ceil(chunk_words)).collect();
        let parts: Vec<Part> = crate::json_viewer_engine::indexing::workers::install(|| {
            chunks
                .par_iter()
                .map(|&c| {
                    let w0 = c * chunk_words;
                    let w1 = (w0 + chunk_words).min(words);
                    let mut esc = EscapeScanner::new(escaped(data, w0 * WORD, escaped0));
                    let (mut anchored, mut state) = (false, false);
                    let mut part = Part {
                        delim: Vec::with_capacity(w1 - w0),
                        newline: Vec::with_capacity(w1 - w0),
                        rel: Vec::with_capacity(w1 - w0),
                        end: (false, false),
                    };
                    for w in w0..w1 {
                        let src = data
                            .get(w * WORD..((w + 1) * WORD).min(data.len()))
                            .unwrap_or(&[]);
                        let m = match <&[u8; WORD]>::try_from(src) {
                            Ok(block) => classify_strings(block),
                            Err(_) => {
                                let mut block = [0u8; WORD];
                                if let Some(dst) = block.get_mut(..src.len()) {
                                    dst.copy_from_slice(src);
                                }
                                classify_strings(&block)
                            }
                        };
                        let (escaped, _) = esc.next(m.backslash);
                        let d = m.quote & !escaped;
                        part.rel.push((anchored, state));
                        if m.newline == 0 {
                            state ^= parity(d);
                        } else {
                            let last = (WORD - 1) - m.newline.leading_zeros() as usize;
                            state = parity(d & !below(last + 1));
                            anchored = true;
                        }
                        part.delim.push(d);
                        part.newline.push(m.newline);
                    }
                    part.end = (anchored, state);
                    part
                })
                .collect()
        });
        let mut entry = Vec::with_capacity(parts.len());
        let mut state = inside0;
        for part in &parts {
            entry.push(state);
            state = if part.end.0 {
                part.end.1
            } else {
                state ^ part.end.1
            };
        }
        Strings {
            parts,
            entry,
            chunk_words,
        }
    }

    /// Word `w`: (delimiters, newlines, in a string at its first byte).
    fn word(&self, w: usize) -> Option<(u64, u64, bool)> {
        let (c, i) = (w / self.chunk_words, w % self.chunk_words);
        let part = self.parts.get(c)?;
        let (anchored, st) = *part.rel.get(i)?;
        let inside = if anchored {
            st
        } else {
            st ^ self.entry.get(c).copied().unwrap_or(false)
        };
        Some((*part.delim.get(i)?, *part.newline.get(i)?, inside))
    }

    /// In a string at byte `p` (`p <= data.len()`).
    fn inside_at(&self, p: usize) -> bool {
        let low = below(p % WORD);
        let (d, nl, inside) = self.word(p / WORD).unwrap_or_default();
        let (d, nl) = (d & low, nl & low);
        if nl == 0 {
            inside ^ parity(d)
        } else {
            let last = (WORD - 1) - nl.leading_zeros() as usize;
            parity(d & !below(last + 1))
        }
    }

    fn is_delim(&self, p: usize) -> bool {
        self.word(p / WORD)
            .is_some_and(|(d, _, _)| (d >> (p % WORD)) & 1 == 1)
    }

    /// The first delimiter or `\n` at or after `p`: (position, is a delimiter).
    fn next_end(&self, p: usize) -> Option<(usize, bool)> {
        let mut w = p / WORD;
        let mut mask = !below(p % WORD);
        while let Some((d, nl, _)) = self.word(w) {
            let any = (d | nl) & mask;
            if any != 0 {
                let b = any.trailing_zeros() as usize;
                return Some((w * WORD + b, (d >> b) & 1 == 1));
            }
            w += 1;
            mask = !0;
        }
        None
    }

    /// The last delimiter before `p`.
    fn prev_delim(&self, p: usize) -> Option<usize> {
        let mut w = p / WORD;
        let mut mask = below(p % WORD);
        loop {
            let d = self.word(w).map_or(0, |(d, _, _)| d) & mask;
            if d != 0 {
                return Some(w * WORD + (WORD - 1) - d.leading_zeros() as usize);
            }
            w = w.checked_sub(1)?;
            mask = !0;
        }
    }
}

/// A value token (string or scalar) and whether it is the value of a matching member.
#[derive(Clone, Copy, Debug)]
struct Token {
    start: u64,
    key_ok: bool,
}

enum Verdict {
    Hit {
        pos: u64,
        token: u64,
    },
    /// Inside the last string of the block, whose role (key or value) is decided by bytes not
    /// read yet. `close`: its closing delimiter if already seen.
    Pending {
        pos: u64,
        close: Option<u64>,
    },
}

/// Hits waiting for the role of the string they are in (see [`Verdict::Pending`]).
struct Pending {
    hits: Vec<u64>,
    /// Hits beyond the stored ones.
    extra: u64,
    last: u64,
    close: Option<u64>,
}

/// State carried from one block of a scoped search to the next.
#[derive(Default)]
struct Carry {
    /// In a string at the next block's first byte.
    inside: bool,
    /// The next block's first byte follows an odd run of backslashes.
    escaped: bool,
    /// [`Filter::Pair`]: the value token in flight at the next block's first unexamined byte.
    token: Option<Token>,
    pending: Option<Pending>,
    /// [`Filter::Pair`]: the token of the last hit (one hit per member).
    last_token: Option<u64>,
}

/// A string around a hit: its opening delimiter and its end (closing delimiter, or the newline
/// of a broken line, see [`Strings::next_end`]); `None`: beyond the block.
type Bounds = (Option<usize>, Option<(usize, bool)>);

/// One block of a scoped search; positions are relative to `data` unless named `abs`/`pos`.
struct Round<'a> {
    data: &'a [u8],
    strings: Strings,
    /// Absolute offset of `data[0]`.
    abs: u64,
    /// Absolute offset of the first byte not examined in an earlier block.
    scan_abs: u64,
    eof: bool,
    case_insensitive: bool,
    /// The value token in flight at `scan_abs`.
    carry: Option<Token>,
}

impl Round<'_> {
    fn byte(&self, i: usize) -> Option<u8> {
        self.data.get(i).copied()
    }

    /// The role of a string by the first non-whitespace byte from `from` on (the byte after its
    /// closing delimiter): `:` makes it a key. `None`: decided by bytes not read yet.
    fn role_from(&self, from: usize) -> Option<Role> {
        let next = self
            .data
            .get(from..)
            .and_then(|t| t.iter().copied().find(|&b| !is_ws(b)));
        match next {
            Some(b':') => Some(Role::Key),
            Some(_) => Some(Role::Value),
            None if self.eof => Some(Role::Value),
            None => None,
        }
    }

    fn key_eq(&self, forms: &[Vec<u8>], key: &[u8]) -> bool {
        forms.iter().any(|f| {
            if self.case_insensitive {
                f.eq_ignore_ascii_case(key)
            } else {
                f.as_slice() == key
            }
        })
    }

    /// Is the value starting at `s` the value of a member whose key is one of `forms`?
    fn member_of(&self, s: usize, forms: &[Vec<u8>]) -> bool {
        let skip_ws = |mut j: usize| {
            while j > 0 && self.byte(j - 1).is_some_and(is_ws) {
                j -= 1;
            }
            j
        };
        let j = skip_ws(s);
        if j == 0 || self.byte(j - 1) != Some(b':') {
            return false;
        }
        let Some(close) = skip_ws(j - 1).checked_sub(1) else {
            return false;
        };
        if !self.strings.is_delim(close) || !self.strings.inside_at(close) {
            return false;
        }
        self.strings
            .prev_delim(close)
            .and_then(|open| self.data.get(open + 1..close))
            .is_some_and(|key| self.key_eq(forms, key))
    }

    /// The value token starting at `s`.
    fn token(&self, s: usize, forms: &[Vec<u8>]) -> Option<Token> {
        let start = self.abs + s as u64;
        if start < self.scan_abs {
            // In flight at the block boundary: its key was checked in the previous block.
            return self.carry;
        }
        Some(Token {
            start,
            key_ok: self.member_of(s, forms),
        })
    }

    /// Start of the scalar token containing `i`.
    fn scalar_start(&self, i: usize) -> usize {
        let mut j = i;
        while j > 0 && self.byte(j - 1).is_some_and(is_scalar) {
            j -= 1;
        }
        j
    }

    /// The value token in flight at `l` (it contains bytes `l − 1` and `l`).
    fn token_at(&self, l: usize, forms: &[Vec<u8>]) -> Option<Token> {
        if self.strings.inside_at(l) {
            return match self.strings.prev_delim(l) {
                Some(open) => self.token(open, forms),
                None => self.carry,
            };
        }
        if l > 0 && self.byte(l - 1).is_some_and(is_scalar) && self.byte(l).is_some_and(is_scalar) {
            return self.token(self.scalar_start(l - 1), forms);
        }
        None
    }

    fn string_bounds(&self, start: usize, cached: &mut Option<Bounds>) -> Bounds {
        if let Some((open, end)) = *cached
            && open.is_none_or(|quote| quote < start)
            && end.is_none_or(|(close, _)| start <= close)
        {
            return (open, end);
        }
        let bounds = (self.strings.prev_delim(start), self.strings.next_end(start));
        *cached = Some(bounds);
        bounds
    }

    /// Classifies the candidates `(start, end)` (ascending, one per start) of one sub-slice.
    fn classify(&self, filter: &Filter, candidates: &[(usize, usize)], out: &mut Vec<Verdict>) {
        // Hits cluster in few strings / tokens: their bounds, role and key are looked up once.
        let mut span: Option<Bounds> = None;
        let mut role_cache: Option<(usize, Option<Role>)> = None;
        let mut token_cache: Option<(usize, Option<Token>)> = None;
        let mut role_of = |close: usize| match role_cache {
            Some((cached_close, role)) if cached_close == close => role,
            _ => {
                let role = self.role_from(close + 1);
                role_cache = Some((close, role));
                role
            }
        };
        let mut token_of = |token_start: usize, forms: &[Vec<u8>]| match token_cache {
            Some((cached_start, token)) if cached_start == token_start => token,
            _ => {
                let token = self.token(token_start, forms);
                token_cache = Some((token_start, token));
                token
            }
        };
        for &(start, hit_end) in candidates {
            let pos = self.abs + start as u64;
            let hit = Verdict::Hit { pos, token: pos };
            if !self.strings.inside_at(start) {
                // Outside strings only a piece of a number / literal is a value.
                let scalar = self
                    .data
                    .get(start..hit_end)
                    .is_some_and(|bytes| bytes.iter().all(|&byte| is_scalar(byte)));
                match filter {
                    Filter::All => out.push(hit),
                    Filter::Role(Role::Value) if scalar => out.push(hit),
                    Filter::Pair(forms) if scalar => {
                        if let Some(token) = token_of(self.scalar_start(start), forms)
                            && token.key_ok
                        {
                            out.push(Verdict::Hit {
                                pos,
                                token: token.start,
                            });
                        }
                    }
                    _ => {}
                }
                continue;
            }
            let (open, end) = self.string_bounds(start, &mut span);
            if end.is_some_and(|(closing, _)| hit_end > closing) {
                continue; // runs out of the string
            }
            let close = end.and_then(|(closing, quote)| quote.then_some(closing));
            let abs_close = close.map(|closing| self.abs + closing as u64);
            match filter {
                Filter::All => out.push(hit),
                Filter::Role(want) => match close {
                    // Open to the end of the block: decided later.
                    None if end.is_none() && !self.eof => {
                        out.push(Verdict::Pending { pos, close: None });
                    }
                    // Unterminated at EOF or at a broken line: a value.
                    None if *want == Role::Value => out.push(hit),
                    None => {}
                    Some(closing) => match role_of(closing) {
                        None => out.push(Verdict::Pending {
                            pos,
                            close: abs_close,
                        }),
                        Some(role) if role == *want => out.push(hit),
                        Some(_) => {}
                    },
                },
                Filter::ExactKey(forms) => {
                    let (Some(closing), Some(opening)) = (close, open) else {
                        continue;
                    };
                    if opening + 1 != start
                        || !self
                            .data
                            .get(start..closing)
                            .is_some_and(|key| self.key_eq(forms, key))
                    {
                        continue;
                    }
                    match role_of(closing) {
                        None => out.push(Verdict::Pending {
                            pos,
                            close: abs_close,
                        }),
                        Some(Role::Key) => out.push(hit),
                        Some(Role::Value) => {}
                    }
                }
                Filter::Pair(forms) => {
                    let token = match open {
                        Some(opening) => token_of(opening, forms),
                        None => self.carry,
                    };
                    if let Some(token) = token
                        && token.key_ok
                    {
                        out.push(Verdict::Hit {
                            pos,
                            token: token.start,
                        });
                    }
                }
            }
        }
    }

    /// The role of the string the pending hits are in, if this block decides it.
    fn decide(&self, p: &mut Pending) -> Option<Role> {
        let close = match p.close {
            Some(c) => c,
            None => {
                // The string was open to the end of the previous block: it ends at the first
                // delimiter (or broken line) after the last pending hit.
                let from = if p.last >= self.abs {
                    (p.last - self.abs) as usize + 1
                } else {
                    0
                };
                match self.strings.next_end(from) {
                    Some((c, true)) => self.abs + c as u64,
                    Some((_, false)) => return Some(Role::Value),
                    None if self.eof => return Some(Role::Value),
                    None => return None,
                }
            }
        };
        p.close = Some(close);
        // Between `close` and `data[0]` there was only whitespace.
        let from = if close >= self.abs {
            (close - self.abs) as usize + 1
        } else {
            0
        };
        self.role_from(from)
    }
}

/// Unscoped block: every occurrence starting in `[from, limit)`.
fn plain_round(
    ac: &AhoCorasick,
    data: &[u8],
    abs: u64,
    from: usize,
    limit: usize,
    overlap: usize,
    sub: usize,
) -> Vec<u64> {
    let starts: Vec<usize> = (from..limit).step_by(sub).collect();
    let mut hits: Vec<u64> = crate::json_viewer_engine::indexing::workers::install(|| {
        starts
            .par_iter()
            .flat_map_iter(|&s| {
                let e = (s + sub).min(limit);
                let hay_end = (e + overlap).min(data.len());
                let hay = data.get(s..hay_end).unwrap_or(&[]);
                ac.find_overlapping_iter(hay)
                    .map(move |m| s + m.start())
                    .filter(move |&p| p < e)
                    .collect::<Vec<_>>()
            })
            .map(|p| abs + p as u64)
            .collect()
    });
    hits.sort_unstable();
    hits.dedup();
    hits
}

/// Geometry of one block: `data[from..limit)` is examined, `data[keep..]` is carried over.
struct Span {
    abs: u64,
    from: usize,
    limit: usize,
    keep: usize,
    eof: bool,
}

/// Scoped block: the hits passing the filter (at most `max_hits` stored) and their count.
#[allow(clippy::too_many_arguments)]
fn scoped_round(
    ac: &AhoCorasick,
    filter: &Filter,
    data: &[u8],
    span: &Span,
    overlap: usize,
    sub: usize,
    max_hits: usize,
    case_insensitive: bool,
    carry: &mut Carry,
) -> (Vec<u64>, u64) {
    let len = data.len();
    let esc = carry.escaped;
    let round = Round {
        data,
        strings: Strings::build(data, carry.inside, esc),
        abs: span.abs,
        scan_abs: span.abs + span.from as u64,
        eof: span.eof,
        case_insensitive,
        carry: carry.token,
    };
    // Finer slices than the plain search: classifying dense hits (e.g. a common key) costs more
    // than finding them, and unequal slices would leave threads idle.
    let sub = (sub / 4).max(1);
    let starts: Vec<usize> = (span.from..span.limit).step_by(sub).collect();
    let limit = span.limit;
    let verdicts: Vec<Verdict> = crate::json_viewer_engine::indexing::workers::install(|| {
        starts
            .par_iter()
            .flat_map_iter(|&s| {
                let e = (s + sub).min(limit);
                let hay_end = (e + overlap).min(len);
                let hay = data.get(s..hay_end).unwrap_or(&[]);
                let mut cands: Vec<(usize, usize)> = ac
                    .find_overlapping_iter(hay)
                    .map(|m| (s + m.start(), s + m.end()))
                    .filter(|&(p, _)| p < e)
                    .collect();
                // One candidate per start, the shortest (the likeliest to fit in its string).
                cands.sort_unstable();
                cands.dedup_by_key(|c| c.0);
                let mut out = Vec::new();
                round.classify(filter, &cands, &mut out);
                out
            })
            .collect()
    });

    let want = match filter {
        Filter::Role(r) => Some(*r),
        Filter::ExactKey(_) => Some(Role::Key),
        _ => None,
    };
    let mut hits = Vec::new();
    let mut count = 0u64;
    let mut pending = carry.pending.take();
    if let Some(mut p) = pending.take() {
        match round.decide(&mut p) {
            Some(role) => {
                if Some(role) == want {
                    count += p.hits.len() as u64 + p.extra;
                    hits.extend(p.hits);
                }
            }
            None => pending = Some(p),
        }
    }
    for v in verdicts {
        match v {
            Verdict::Hit { pos, token } => {
                if matches!(filter, Filter::Pair(_)) {
                    if carry.last_token == Some(token) {
                        continue;
                    }
                    carry.last_token = Some(token);
                }
                count += 1;
                if hits.len() < max_hits {
                    hits.push(pos);
                }
            }
            Verdict::Pending { pos, close } => {
                let p = pending.get_or_insert_with(|| Pending {
                    hits: Vec::new(),
                    extra: 0,
                    last: pos,
                    close: None,
                });
                if p.hits.len() < max_hits {
                    p.hits.push(pos);
                } else {
                    p.extra += 1;
                }
                p.last = pos;
                p.close = close;
            }
        }
    }
    carry.pending = pending;
    // State at the start of the next block.
    carry.inside = round.strings.inside_at(span.keep);
    carry.escaped = escaped(data, span.keep, esc);
    carry.token = match filter {
        Filter::Pair(forms) if !span.eof => round.token_at(limit, forms),
        _ => None,
    };
    (hits, count)
}

/// Searches a reader. `block`/`sub`: block size and parallel sub-slice (adjustable for tests).
#[allow(clippy::too_many_arguments)]
pub fn search_reader_with<R: Read>(
    reader: R,
    query: &SearchQuery,
    max_hits: usize,
    block: usize,
    sub: usize,
    cancel: &AtomicBool,
    sink: impl FnMut(SearchEvent),
) -> Result<u64, CoreError> {
    search_impl(reader, query, max_hits, block, sub, HISTORY, cancel, sink)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn search_impl<R: Read>(
    mut reader: R,
    query: &SearchQuery,
    max_hits: usize,
    block: usize,
    sub: usize,
    history: usize,
    cancel: &AtomicBool,
    mut sink: impl FnMut(SearchEvent),
) -> Result<u64, CoreError> {
    let started = Instant::now();
    let pats = patterns_for(query.hit_text());
    if pats.is_empty() {
        sink(SearchEvent::Done {
            total: 0,
            elapsed: started.elapsed(),
        });
        return Ok(0);
    }
    let filter = query.filter();
    let scoped = !matches!(filter, Filter::All);
    let ac = build(&pats, query.case_insensitive)?;
    let max_len = pats.iter().map(Vec::len).max().unwrap_or(0);
    // A scoped search also needs the byte after a hit (the closing quote of an exact key).
    let overlap = if scoped {
        max_len
    } else {
        max_len.saturating_sub(1)
    };
    let history = if scoped { history.max(1) } else { 0 };
    let block = block.max(overlap + 1);
    let sub = sub.max(1);
    // `buf[..filled]` = [examined history | unexamined tail of the previous block | new bytes];
    // `buf_abs` is the absolute offset of buf[0], `from` the first unexamined byte. The carried
    // part never exceeds `history + overlap`, so the buffer is allocated (and zeroed) once.
    let mut buf = vec![0u8; history + overlap + block];
    let mut buf_abs = 0u64;
    let mut carried = 0usize;
    let mut from = 0usize;
    let mut carry = Carry::default();
    let mut scanned = 0u64;
    let mut total = 0u64;
    let mut stored = 0usize;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        let mut filled = carried;
        while filled < carried + block {
            let Some(dst) = buf.get_mut(filled..carried + block) else {
                break;
            };
            match reader.read(dst) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(CoreError::Io(e)),
            }
        }
        let fresh = filled - carried;
        let eof = filled < carried + block;
        let data = buf.get(..filled).unwrap_or(&[]);
        // This round only accepts hits STARTING before `limit`; the tail (last `overlap`
        // bytes) moves to the start of the next round, so nothing is counted twice.
        let limit = if eof {
            data.len()
        } else {
            data.len().saturating_sub(overlap)
        };
        let span = Span {
            abs: buf_abs,
            from,
            limit,
            keep: limit.saturating_sub(history),
            eof,
        };
        let (mut hits, n) = if scoped {
            scoped_round(
                &ac,
                &filter,
                data,
                &span,
                overlap,
                sub,
                max_hits,
                query.case_insensitive,
                &mut carry,
            )
        } else {
            let hits = plain_round(&ac, data, buf_abs, from, limit, overlap, sub);
            let n = hits.len() as u64;
            (hits, n)
        };
        total += n;
        if stored < max_hits && !hits.is_empty() {
            hits.truncate(max_hits - stored);
            stored += hits.len();
            sink(SearchEvent::Hits(hits));
        }
        scanned += fresh as u64;
        sink(SearchEvent::Progress { scanned });
        if eof {
            break;
        }
        buf_abs += span.keep as u64;
        buf.copy_within(span.keep..filled, 0);
        carried = filled - span.keep;
        from = limit - span.keep;
    }
    sink(SearchEvent::Done {
        total,
        elapsed: started.elapsed(),
    });
    Ok(total)
}

pub struct SearchHandle {
    pub events: Receiver<SearchEvent>,
    cancel: Arc<AtomicBool>,
}

impl SearchHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for SearchHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Searches the file on a background thread (up to `file_len` bytes); sends at most `max_hits`
/// offsets, but counts the full total.
pub fn spawn_search(
    path: &Path,
    file_len: u64,
    query: SearchQuery,
    max_hits: usize,
    notify: impl Fn() + Send + 'static,
) -> Result<SearchHandle, CoreError> {
    let file = open_sequential(path)?;
    spawn_search_in(file.take(file_len), query, max_hits, notify)
}

/// Background search over an arbitrary reader — hits are offsets in that reader.
pub fn spawn_search_in<R: Read + Send + 'static>(
    reader: R,
    query: SearchQuery,
    max_hits: usize,
    notify: impl Fn() + Send + 'static,
) -> Result<SearchHandle, CoreError> {
    let (tx, rx) = unbounded();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel2 = Arc::clone(&cancel);
    std::thread::Builder::new()
        .name("jv-search".into())
        .spawn(move || {
            let tx2 = tx.clone();
            let r = catch_unwind(AssertUnwindSafe(|| {
                search_reader_with(reader, &query, max_hits, BLOCK, SUB, &cancel2, |e| {
                    let _ = tx2.send(e);
                    notify();
                })
            }));
            match r {
                Ok(Ok(_)) | Ok(Err(CoreError::Cancelled)) => {}
                Ok(Err(e)) => {
                    let _ = tx.send(SearchEvent::Failed(e.to_string()));
                }
                Err(_) => {
                    let _ = tx.send(SearchEvent::Failed("the search thread panicked".into()));
                }
            }
            notify();
        })?;
    Ok(SearchHandle { events: rx, cancel })
}

#[cfg(test)]
pub(crate) mod tests;
