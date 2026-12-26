//! Virtual source-text view. Uses the parser's sparse line index, not a second
//! scan or a Vec of all lines. Long-line row mapping follows jsonviewer's
//! nav/raw.rs, adapted to immutable Source (see THIRD_PARTY.md).

use crate::json_viewer_engine::{
    indexing::catalog::{LONG_LINE, LongLine, Skeleton},
    storage::file::Source,
};

/// Long minified lines wrap by byte position. Short lines can be panned
/// horizontally. UTF-8 boundaries are adjusted without losing characters.
pub const WRAP_BYTES: u64 = 64;
const SCAN: usize = 1 << 20;

#[derive(Clone, Debug)]
pub struct TextRow {
    pub line: u64,
    pub continuation: bool,
    pub start: u64,
    pub end: u64,
    pub display_start: u64,
    pub text: String,
}

#[derive(Clone, Copy)]
struct Span {
    start: u64,
    end: u64,
    wrapped: bool,
}

impl Span {
    fn text_row(
        self,
        src: &Source,
        line: u64,
        continuation: bool,
        column: u64,
        width: u64,
    ) -> TextRow {
        let display_start = char_ceil(
            src,
            self.start.saturating_add(column).min(self.end),
            self.end,
        );
        let display_end = char_ceil(
            src,
            display_start
                .saturating_add(width.clamp(1, 1024))
                .min(self.end),
            self.end,
        );
        let bytes = src.read_range(display_start, display_end);
        let text = String::from_utf8_lossy(&bytes).into_owned();

        TextRow {
            line,
            continuation,
            start: self.start,
            end: self.end,
            display_start,
            text,
        }
    }
}

fn nth_lf_in(src: &Source, from: u64, to: u64, mut n: u64) -> Option<u64> {
    let mut pos = from;
    while pos < to {
        let len = (to - pos).min(SCAN as u64) as usize;
        let bytes = src.read_range(pos, pos + len as u64);
        if bytes.is_empty() {
            return None;
        }
        for i in memchr::memchr_iter(b'\n', &bytes) {
            if n == 0 {
                return Some(pos + i as u64);
            }
            n -= 1;
        }
        pos += bytes.len() as u64;
    }
    None
}

fn line_start(src: &Source, skel: &Skeleton, line: u64) -> Option<u64> {
    if line == 0 {
        return Some(0);
    }
    let k = line - 1;
    let marks = &skel.line_table;
    let i = marks
        .partition_point(|m| m.newlines_before <= k)
        .checked_sub(1)?;
    let mark = marks.get(i)?;
    let end = marks
        .get(i + 1)
        .map_or(skel.indexed_until, |m| m.offset)
        .min(src.len());
    nth_lf_in(src, mark.offset, end, k - mark.newlines_before).map(|p| p + 1)
}

fn char_ceil(src: &Source, pos: u64, end: u64) -> u64 {
    if pos >= end {
        return end;
    }
    let b = src.read_range(pos, pos.saturating_add(4).min(end));
    pos + b.iter().take_while(|&&c| c & 0xc0 == 0x80).count().min(3) as u64
}

fn wrap_rows(len: u64) -> u64 {
    len.div_ceil(WRAP_BYTES).max(1)
}

/// One prefix entry per indexed long line, never per display row. The last
/// unfinished line is represented by the known prefix only.
#[derive(Default)]
pub struct TextLayout {
    longs: Vec<(LongLine, u64)>,
    lines: u64,
    extra: u64,
    known: u64,
    published_longs: usize,
}

impl TextLayout {
    pub fn new(src: &Source, skel: &Skeleton) -> Self {
        let mut result = Self::default();
        result.update(src, skel);
        result
    }

    /// Index deltas append finalized long lines. Do not rebuild the prefix
    /// table on each delta; replace only the provisional last line.
    pub fn update(&mut self, src: &Source, skel: &Skeleton) {
        let known = skel.indexed_until.min(src.len());
        if known == 0 {
            return;
        }
        let Some(last_line) = skel.line_of(src, known) else {
            return;
        };
        let Some(last_start) = line_start(src, skel, last_line) else {
            return;
        };
        if self.longs.len() > self.published_longs
            && let Some((_, prior_extra)) = self.longs.pop()
        {
            self.extra = prior_extra;
        }
        for &x in skel.long_lines.iter().skip(self.published_longs) {
            self.push_long(x);
        }
        self.published_longs = skel.long_lines.len();
        self.known = known;
        self.lines = last_line + 1;
        // A minified document is often one line. Show its indexed prefix
        // immediately, even before the indexer publishes the closed line.
        if known - last_start > LONG_LINE
            && self.longs.last().is_none_or(|(x, _)| x.start != last_start)
        {
            self.push_long(LongLine {
                start: last_start,
                len: known - last_start,
                line: last_line,
            });
        }
    }

    fn push_long(&mut self, x: LongLine) {
        self.longs.push((x, self.extra));
        self.extra += wrap_rows(x.len) - 1;
    }

    pub fn count(&self) -> u64 {
        self.lines + self.extra
    }

    fn row_of_line(&self, line: u64) -> u64 {
        let i = self.longs.partition_point(|(x, _)| x.line < line);
        line + i
            .checked_sub(1)
            .and_then(|j| self.longs.get(j))
            .map_or(0, |(x, extra)| *extra + wrap_rows(x.len) - 1)
    }

    fn line_of_row(&self, row: u64) -> (u64, u64) {
        let i = self
            .longs
            .partition_point(|(x, extra)| x.line + *extra <= row);
        if let Some((x, extra)) = i.checked_sub(1).and_then(|j| self.longs.get(j)) {
            let first = x.line + *extra;
            let n = wrap_rows(x.len);
            if row - first < n {
                (x.line, row - first)
            } else {
                (row - (*extra + n - 1), 0)
            }
        } else {
            (row, 0)
        }
    }

    fn long(&self, line: u64) -> Option<LongLine> {
        self.longs
            .binary_search_by_key(&line, |(x, _)| x.line)
            .ok()
            .map(|i| self.longs[i].0)
    }

    fn span(&self, src: &Source, line: u64, wrap_index: u64, start: u64) -> Option<Span> {
        if line >= self.lines {
            return None;
        }
        if let Some(long_line) = self.long(line) {
            let end = long_line.start + long_line.len;
            let wrap_start = char_ceil(src, long_line.start + wrap_index * WRAP_BYTES, end);
            let wrap_end = char_ceil(src, long_line.start + (wrap_index + 1) * WRAP_BYTES, end);
            Some(Span {
                start: wrap_start,
                end: wrap_end,
                wrapped: true,
            })
        } else {
            let end = if line + 1 == self.lines {
                self.known
            } else {
                nth_lf_in(
                    src,
                    start,
                    start.saturating_add(LONG_LINE + 1).min(self.known),
                    0,
                )?
            };
            Some(Span {
                start,
                end,
                wrapped: false,
            })
        }
    }

    pub fn visible(
        &self,
        src: &Source,
        skel: &Skeleton,
        top: u64,
        count: usize,
        column: u64,
        width: u64,
    ) -> Vec<TextRow> {
        if top >= self.count() {
            return Vec::new();
        }
        let (mut line, mut wrap_index) = self.line_of_row(top);
        let Some(mut start) = self
            .long(line)
            .map(|long_line| long_line.start)
            .or_else(|| line_start(src, skel, line))
        else {
            return Vec::new();
        };
        let mut result = Vec::new();
        for _ in 0..count.min(2048) {
            let Some(span) = self.span(src, line, wrap_index, start) else {
                break;
            };
            result.push(span.text_row(src, line, wrap_index != 0, column, width));
            if span.wrapped
                && self
                    .long(line)
                    .is_some_and(|long_line| wrap_index + 1 < wrap_rows(long_line.len))
            {
                wrap_index += 1;
            } else {
                start = span.end.saturating_add(1);
                line += 1;
                wrap_index = 0;
            }
        }
        result
    }

    /// Display row and byte column for a source offset (including search hits).
    pub fn locate(&self, src: &Source, skel: &Skeleton, offset: u64) -> Option<(u64, u64)> {
        if self.lines == 0 || offset > self.known {
            return None;
        }
        let line = skel.line_of(src, offset)?;
        let line_start_offset = self
            .long(line)
            .map(|long_line| long_line.start)
            .or_else(|| line_start(src, skel, line))?;
        if let Some(long_line) = self.long(line) {
            let mut wrap_index =
                ((offset - line_start_offset) / WRAP_BYTES).min(wrap_rows(long_line.len) - 1);
            let end = long_line.start + long_line.len;
            if wrap_index > 0
                && char_ceil(src, line_start_offset + wrap_index * WRAP_BYTES, end) > offset
            {
                wrap_index -= 1;
            }
            let start = char_ceil(src, line_start_offset + wrap_index * WRAP_BYTES, end);
            Some((
                self.row_of_line(line) + wrap_index,
                offset.saturating_sub(start),
            ))
        } else {
            Some((
                self.row_of_line(line),
                offset.saturating_sub(line_start_offset),
            ))
        }
    }
}

#[cfg(test)]
mod tests;
