use super::builder::{Builder, Frame};
use super::skeleton::{BigContainer, ContainerKind};
use crate::json_viewer_engine::storage::options::IndexConfig;
use crate::json_viewer_engine::syntax::diagnostics::ParseError;
use crate::json_viewer_engine::syntax::scanner::{ChunkTokens, Tok, tok_kind};
use std::ops::Range;

const NONE: u32 = u32::MAX;

#[inline]
fn u32c(v: usize) -> u32 {
    u32::try_from(v).unwrap_or(NONE)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Item {
    Replay(Range<u32>),
    Segment(u32),
    RawFrom(u32),
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    open_tok: u32,
    last_tok: u32,
    last_str_tok: u32,
    c_start: u32,
    c_end: u32,
    e_start: u32,
    e_end: u32,
    error_count: u32,
    tail: bool,
    extra_lines: u32,
    extra_saved: u32,
}

#[derive(Debug, Default)]
pub struct Stage2Chunk {
    items: Vec<Item>,
    segments: Vec<Segment>,
    containers: Vec<BigContainer>,
    errors: Vec<ParseError>,
    tail: Vec<Frame>,
}

impl Stage2Chunk {
    #[cfg(test)]
    pub fn replayed_tokens(&self, total_tokens: usize) -> usize {
        self.items
            .iter()
            .map(|it| match it {
                Item::Replay(r) => r.len(),
                Item::RawFrom(t) => total_tokens.saturating_sub(*t as usize),
                Item::Segment(_) => 0,
            })
            .sum()
    }
}

struct Open {
    open_tok: u32,
    containers: usize,
    errors: usize,
    error_count: u64,
    last_str_tok: u32,
    root_lines: u64,
    root_saved: u64,
}

fn open_kind(kind: Tok) -> ContainerKind {
    if matches!(kind, Tok::ObjOpen | Tok::ObjClose) {
        ContainerKind::Object
    } else {
        ContainerKind::Array
    }
}

fn close_segment(b: &Builder, o: &Open, last_tok: u32, tail: bool) -> Segment {
    let (extra_lines, extra_saved) = match (tail, b.stack.first()) {
        (false, Some(root)) => (
            u32::try_from(root.extra - o.root_lines).unwrap_or(NONE),
            u32::try_from(root.saved - o.root_saved).unwrap_or(NONE),
        ),
        _ => (0, 0),
    };
    Segment {
        extra_lines,
        extra_saved,
        open_tok: o.open_tok,
        last_tok,
        last_str_tok: o.last_str_tok,
        c_start: u32c(o.containers),
        c_end: u32c(b.skel.containers.len()),
        e_start: u32c(o.errors),
        e_end: u32c(b.skel.errors.len()),
        error_count: u32::try_from(b.skel.error_count - o.error_count).unwrap_or(NONE),
        tail,
    }
}

pub fn local_stage2(bytes: &[u8], base: u64, toks: &ChunkTokens, cfg: &IndexConfig) -> Stage2Chunk {
    let mut b = Builder::new(cfg, 0);
    let mut out = Stage2Chunk::default();
    let mut replay_from: Option<u32> = None;
    let mut open: Option<Open> = None;
    let mut resets = toks.string_resets.iter().peekable();
    let n = toks.positions.len();
    for (ti, &p) in toks.positions.iter().enumerate() {
        let ti = u32c(ti);
        let reset = resets.next_if_eq(&&p).is_some();
        let byte = bytes.get(p as usize).copied().unwrap_or(b' ');
        let pos = base + u64::from(p);
        let kind = tok_kind(byte);
        let Some(o) = open.as_mut() else {
            if matches!(kind, Tok::ObjOpen | Tok::ArrOpen) {
                if let Some(r) = replay_from.take() {
                    out.items.push(Item::Replay(r..ti));
                }
                b.error_floor = b.skel.errors.len();
                open = Some(Open {
                    open_tok: ti,
                    containers: b.skel.containers.len(),
                    errors: b.skel.errors.len(),
                    error_count: b.skel.error_count,
                    last_str_tok: NONE,
                    root_lines: b.stack.first().map_or(0, |f| f.extra),
                    root_saved: b.stack.first().map_or(0, |f| f.saved),
                });
                b.promote(pos);
                b.stack.push(Frame::new(pos, open_kind(kind)));
            } else {
                replay_from.get_or_insert(ti);
            }
            continue;
        };
        let needs_outer = match kind {
            Tok::Newline => b.is_ndjson(),
            Tok::ObjClose | Tok::ArrClose => {
                let ck = open_kind(kind);
                !b.stack.iter().skip(1).any(|f| f.kind == ck)
            }
            _ => false,
        };
        if needs_outer {
            out.items.push(Item::RawFrom(o.open_tok));
            b.skel.containers.truncate(o.containers);
            b.skel.errors.truncate(o.errors);
            out.containers = b.skel.containers;
            out.errors = b.skel.errors;
            return out;
        }
        if kind == Tok::Str {
            o.last_str_tok = ti;
        }
        b.token(pos, byte, reset);
        if b.stack.len() == 1 {
            let seg = close_segment(&b, o, ti, false);
            out.segments.push(seg);
            out.items.push(Item::Segment(u32c(out.segments.len() - 1)));
            open = None;
        }
    }
    if let Some(r) = replay_from.take() {
        out.items.push(Item::Replay(r..u32c(n)));
    }
    if let Some(o) = open.take() {
        let seg = close_segment(&b, &o, u32c(n.saturating_sub(1)), true);
        out.segments.push(seg);
        out.items.push(Item::Segment(u32c(out.segments.len() - 1)));
        out.tail = b.stack.split_off(1);
    }
    out.containers = b.skel.containers;
    out.errors = b.skel.errors;
    out
}

impl Builder {
    pub fn apply_stage2(
        &mut self,
        bytes: &[u8],
        base: u64,
        toks: &ChunkTokens,
        st: &Stage2Chunk,
        lines: &super::LineCounts,
    ) {
        let resets = &toks.string_resets;
        let mut r_ptr = 0usize;
        let mut replay = |this: &mut Builder, ti: usize| {
            let Some(&p) = toks.positions.get(ti) else {
                return;
            };
            while resets.get(r_ptr).is_some_and(|&r| r < p) {
                r_ptr += 1;
            }
            let reset = resets.get(r_ptr) == Some(&p);
            let byte = bytes.get(p as usize).copied().unwrap_or(b' ');
            this.token(base + u64::from(p), byte, reset);
        };
        let abs = |ti: u32| -> Option<u64> {
            toks.positions
                .get(ti as usize)
                .map(|&p| base + u64::from(p))
        };
        for item in &st.items {
            match item {
                Item::Replay(r) => {
                    for ti in r.start as usize..r.end as usize {
                        replay(self, ti);
                    }
                }
                Item::RawFrom(t) => {
                    for ti in *t as usize..toks.positions.len() {
                        replay(self, ti);
                    }
                }
                Item::Segment(si) => {
                    let Some(seg) = st.segments.get(*si as usize) else {
                        continue;
                    };
                    let (Some(open_pos), Some(last_pos)) = (abs(seg.open_tok), abs(seg.last_tok))
                    else {
                        continue;
                    };
                    let last_str = if seg.last_str_tok == NONE {
                        None
                    } else {
                        abs(seg.last_str_tok)
                    };
                    self.apply_segment(seg, st, open_pos, last_pos, last_str);
                }
            }
        }
        self.add_lines(base, lines);
        self.skel.indexed_until = base + bytes.len() as u64;
    }

    fn apply_segment(
        &mut self,
        seg: &Segment,
        st: &Stage2Chunk,
        open_pos: u64,
        last_pos: u64,
        last_str: Option<u64>,
    ) {
        self.promote(last_pos);
        self.value_start(open_pos);
        if let Some(top) = self.stack.last_mut() {
            top.extra += u64::from(seg.extra_lines);
            top.saved += u64::from(seg.extra_saved);
        }
        let outer = self.stack.last().and_then(|f| f.skel).unwrap_or(NONE);
        let depth_base = u32c(self.stack.len()) - 1;
        let global_base = u32c(self.skel.containers.len());
        let local_base = seg.c_start;
        let map = |local: u32| -> u32 {
            if local == 0 {
                outer
            } else {
                global_base + (local - local_base)
            }
        };
        if let Some(cs) = st.containers.get(seg.c_start as usize..seg.c_end as usize) {
            for c in cs {
                let mut c = c.clone();
                c.parent = map(c.parent);
                c.depth += depth_base;
                self.skel.containers.push(c);
            }
        }
        let stored = st
            .errors
            .get(seg.e_start as usize..seg.e_end as usize)
            .unwrap_or(&[]);
        for e in stored {
            self.error(e.offset, e.kind);
        }
        self.skel.error_count += u64::from(seg.error_count).saturating_sub(stored.len() as u64);
        if last_str.is_some() {
            self.last_string_start = last_str;
        }
        if seg.tail {
            for f in &st.tail {
                let mut f = f.clone();
                f.skel = f.skel.map(map);
                self.stack.push(f);
            }
            self.promoted = self.stack.iter().take_while(|f| f.skel.is_some()).count();
        }
    }
}
