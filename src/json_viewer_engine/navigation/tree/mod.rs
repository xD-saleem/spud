pub mod lines;

use crate::json_viewer_engine::indexing::catalog::BigContainer;
use crate::json_viewer_engine::indexing::catalog::{ContainerKind, OPEN_END, Skeleton};
use crate::json_viewer_engine::storage::bytes::{ByteSource, Bytes};
use crate::json_viewer_engine::storage::options::{Format, IndexConfig};
use crate::json_viewer_engine::syntax::strings::{decode_string, key_segment, value_after_key};
use crate::json_viewer_engine::syntax::value_window::{
    Context, Kind, NoBig, Stop, Tape, parse_siblings, parse_value, skip_siblings,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeRef {
    Big(u32),
    Small(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildInfo {
    pub ordinal: u64,
    pub start: u64,
    pub key: Option<u64>,
    pub value: u64,
    pub kind: Kind,
    pub n: u64,
    pub big: Option<u32>,
    pub partial: bool,
}

impl ChildInfo {
    pub fn node_ref(&self) -> Option<NodeRef> {
        match (self.big, self.kind.is_container()) {
            (Some(i), _) => Some(NodeRef::Big(i)),
            (None, true) => Some(NodeRef::Small(self.value)),
            _ => None,
        }
    }
}

const CURSORS: usize = 16;

const SKIP_MIN: u64 = 4;

const SKIP_WINDOW: usize = if cfg!(test) { 256 } else { 192 * 1024 };

const SMALL_WINDOW: usize = if cfg!(test) { 96 } else { 64 * 1024 };
const SMALL_WANT: u64 = 64;

const SCAN_BATCH: u64 = 4096;

pub struct Doc<'a, S: ByteSource + ?Sized = [u8]> {
    pub src: &'a S,
    pub ix: &'a Skeleton,
    pub budget: u32,
    cursor: std::sync::Mutex<Vec<(u32, u64, u64)>>,
}

impl<'a, S: ByteSource + ?Sized> Doc<'a, S> {
    pub fn new(src: &'a S, skel: &'a Skeleton, cfg: &IndexConfig) -> Self {
        Self {
            src,
            ix: skel,
            budget: cfg.window_budget(),
            cursor: std::sync::Mutex::new(Vec::new()),
        }
    }

    fn win_len(&self) -> usize {
        self.budget as usize + 64 * 1024
    }

    pub fn root(&self) -> NodeRef {
        NodeRef::Big(0)
    }

    fn skip_gap(&self, tape: &Tape, limit: u64) -> Option<u64> {
        if tape.stop != Stop::Budget {
            return None;
        }
        const STEP: usize = 1 << 20;
        let ws = |c: u8| matches!(c, b' ' | b'\t' | b'\r' | b'\n');
        let (mut p, mut comma) = (tape.end, false);
        let starts_in_ws = {
            let w = self.src.window(p, 1);
            w.bytes()
                .get(usize::try_from(p).ok()?)
                .is_some_and(|&c| ws(c))
        };
        if !starts_in_ws {
            return None;
        }
        while p < limit {
            let w = self.src.window(p, STEP);
            let b = w.bytes();
            let mut moved = false;
            while let Some(&c) = b.get(usize::try_from(p).ok()?) {
                moved = true;
                if ws(c) {
                    p += 1;
                } else if c == b',' && !comma {
                    comma = true;
                    p += 1;
                } else {
                    return Some(p);
                }
                if p >= limit {
                    return None;
                }
            }
            if !moved {
                return None;
            }
        }
        None
    }

    fn siblings_adaptive(
        &self,
        pos: u64,
        ctx: Context,
        want: u64,
    ) -> (crate::json_viewer_engine::storage::bytes::Win<'a>, Tape) {
        const MAX_WINDOW: usize = 64 * 1024 * 1024;
        let mut len = self.win_len();
        loop {
            let w = self.src.window(pos, len);
            let tape = parse_siblings(w.bytes(), pos, ctx, want, self.budget, self.ix);
            let short = !w.bytes().reaches_eof()
                && tape.stop == Stop::Budget
                && tape.resume.is_none()
                && tape
                    .top_level()
                    .last()
                    .is_none_or(|i| tape.node(i).is_some_and(|n| n.partial()));
            if !short || len >= MAX_WINDOW {
                return (w, tape);
            }
            len = (len * 4).min(MAX_WINDOW);
        }
    }

    fn siblings_small(
        &self,
        pos: u64,
        ctx: Context,
        want: u64,
    ) -> Option<(crate::json_viewer_engine::storage::bytes::Win<'a>, Tape)> {
        if want > SMALL_WANT {
            return None;
        }
        let w = self.src.window(pos, SMALL_WINDOW);
        let b = w.bytes();
        if b.end() as u64 >= self.src.len() || b.end() - b.base() >= self.win_len() {
            return None;
        }
        let tape = parse_siblings(b, pos, ctx, want, self.budget, self.ix);
        if tape.error.is_some() || tape.nodes.iter().any(|n| n.partial()) {
            return None;
        }
        let ended_inside = matches!(tape.stop, Stop::Count | Stop::Complete)
            && tape.end < b.end() as u64
            && tape.resume.is_none_or(|r| r < b.end() as u64);
        let stub_past_full = tape.end >= pos.saturating_add(self.win_len() as u64)
            && tape
                .top_level()
                .last()
                .and_then(|i| tape.node(i))
                .is_some_and(|n| n.big());
        (ended_inside || stub_past_full).then_some((w, tape))
    }

    fn context(&self, kind: ContainerKind) -> Context {
        match kind {
            ContainerKind::Root => Context::Root {
                ndjson: self.ix.format == Format::Ndjson,
            },
            ContainerKind::Object => Context::Object,
            ContainerKind::Array => Context::Array,
        }
    }

    fn small_tape(&self, start: u64) -> (crate::json_viewer_engine::storage::bytes::Win<'a>, Tape) {
        let w = self.src.window(start, SMALL_WINDOW);
        let b = w.bytes();
        if (b.end() as u64) < self.src.len() && b.end() - b.base() < self.win_len() {
            let tape = parse_value(b, start, self.budget, &NoBig);
            if matches!(tape.stop, Stop::Count | Stop::Complete)
                && tape.error.is_none()
                && tape.end < b.end() as u64
                && !tape.nodes.iter().any(|n| n.partial())
            {
                return (w, tape);
            }
        }
        let w = self.src.window(start, self.win_len());
        let tape = parse_value(w.bytes(), start, self.budget, &NoBig);
        (w, tape)
    }

    pub fn child_count(&self, node: NodeRef) -> u64 {
        match node {
            NodeRef::Big(i) => self.ix.container(i).map_or(0, |c| c.child_count),
            NodeRef::Small(s) => self
                .small_tape(s)
                .1
                .nodes
                .first()
                .map_or(0, |n| u64::from(n.n())),
        }
    }

    fn info(&self, src: Bytes<'_>, tape: &Tape, i: usize, ordinal: u64) -> Option<ChildInfo> {
        let node = tape.node(i)?;
        let start = tape.start(i)?;
        let key = node.has_key().then_some(start);
        let value = match key {
            Some(k) => match value_after_key(src, k) {
                Some(v) => v,
                None => {
                    value_after_key(self.src.window(k, self.win_len()).bytes(), k).unwrap_or(start)
                }
            },
            None => start,
        };
        let big = node.big().then(|| self.ix.big_at(value)).flatten();
        let n = match big.and_then(|b| self.ix.container(b)) {
            Some(c) => c.child_count,
            None => u64::from(node.n()),
        };
        Some(ChildInfo {
            ordinal,
            start,
            key,
            value,
            kind: node.kind(),
            n,
            big,
            partial: node.partial(),
        })
    }

    pub fn children(&self, node: NodeRef, from: u64, count: usize) -> Vec<ChildInfo> {
        self.children_with(node, from, count, |_, _, _, info| info)
    }

    pub(crate) fn children_with<T>(
        &self,
        node: NodeRef,
        from: u64,
        count: usize,
        mut f: impl FnMut(Bytes<'_>, &Tape, usize, ChildInfo) -> T,
    ) -> Vec<T> {
        let mut out = Vec::with_capacity(count.min(1024));
        let mut last: Option<(u64, u64)> = None;
        match node {
            NodeRef::Small(s) => {
                let (w, tape) = self.small_tape(s);
                for (ord, i) in tape
                    .children(0)
                    .enumerate()
                    .skip(usize::try_from(from).unwrap_or(usize::MAX))
                    .take(count)
                {
                    if let Some(info) = self.info(w.bytes(), &tape, i, ord as u64) {
                        out.push(f(w.bytes(), &tape, i, info));
                    }
                }
            }
            NodeRef::Big(idx) => {
                let Some(c) = self.ix.container(idx) else {
                    return out;
                };
                let Some((mut pos, mut ord)) = c
                    .checkpoint_for_ordinal(from)
                    .map(|ck| (ck.offset, ck.ordinal))
                else {
                    return out;
                };
                let hint = self
                    .cursor
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .find(|c| c.0 == idx)
                    .copied();
                if let Some((_, p, o)) = hint
                    && o <= from
                    && o > ord
                {
                    (pos, ord) = (p, o);
                }
                let ctx = self.context(c.kind);
                let mut first = true;
                if from - ord >= SKIP_MIN && c.end != OPEN_END {
                    let w = self.src.window(pos, SKIP_WINDOW);
                    if let Some(p) = skip_siblings(w.bytes(), pos, ctx, from - ord) {
                        (pos, ord) = (p, from);
                    }
                }
                while out.len() < count && ord < c.child_count {
                    let want = (from.saturating_sub(ord)) + (count - out.len()) as u64;
                    let (w, tape) = match first.then(|| self.siblings_small(pos, ctx, want)) {
                        Some(Some(hit)) => hit,
                        _ => self.siblings_adaptive(pos, ctx, want),
                    };
                    first = false;
                    for i in tape.top_level() {
                        if ord >= from
                            && out.len() < count
                            && let Some(info) = self.info(w.bytes(), &tape, i, ord)
                        {
                            last = Some((info.start, info.ordinal));
                            out.push(f(w.bytes(), &tape, i, info));
                        }
                        ord += 1;
                    }
                    if out.len() >= count {
                        break;
                    }
                    match (tape.stop, tape.resume) {
                        (Stop::Count | Stop::Budget, Some(r)) if r > pos => pos = r,
                        (Stop::Complete, _) => break,
                        _ => match checkpoint_exactly(c, ord, pos) {
                            Some(o) => pos = o,
                            None => match self.skip_gap(&tape, c.end) {
                                Some(o) if o > pos => pos = o,
                                _ => break,
                            },
                        },
                    }
                }
                if let Some((start, ordinal)) = last {
                    let mut cur = self.cursor.lock().unwrap_or_else(|e| e.into_inner());
                    let entry = (idx, start, ordinal);
                    match cur.iter_mut().find(|c| c.0 == idx) {
                        Some(c) => *c = entry,
                        None => {
                            if cur.len() >= CURSORS {
                                cur.remove(0);
                            }
                            cur.push(entry);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn child(&self, node: NodeRef, ordinal: u64) -> Option<ChildInfo> {
        self.children(node, ordinal, 1).into_iter().next()
    }

    pub fn resolve(&self, path: &[u64]) -> Option<Vec<ChildInfo>> {
        let mut node = self.root();
        let mut out = Vec::with_capacity(path.len());
        for (depth, &ord) in path.iter().enumerate() {
            let info = self.child(node, ord)?;
            out.push(info);
            if depth + 1 < path.len() {
                node = info.node_ref()?;
            }
        }
        Some(out)
    }

    pub fn locate(&self, offset: u64) -> Vec<ChildInfo> {
        self.locate_from(offset, &[])
    }

    pub fn locate_from(&self, offset: u64, hint: &[ChildInfo]) -> Vec<ChildInfo> {
        let mut path: Vec<ChildInfo> = Vec::new();
        let mut node = self.root();
        loop {
            let same = path.len() < hint.len()
                && path.iter().zip(hint).all(|(a, b)| a.ordinal == b.ordinal);
            let h = hint.get(path.len()).filter(|_| same);
            let next = match node {
                NodeRef::Big(idx) => self.locate_in_big(idx, offset, h),
                NodeRef::Small(s) => {
                    self.locate_in_small(s, offset, &mut path);
                    return path;
                }
            };
            match next {
                Some(info) => {
                    path.push(info);
                    match info.node_ref() {
                        Some(r) => node = r,
                        None => return path,
                    }
                }
                None => return path,
            }
        }
    }

    fn locate_in_big(&self, idx: u32, offset: u64, hint: Option<&ChildInfo>) -> Option<ChildInfo> {
        let c = self.ix.container(idx)?;
        if c.kind != ContainerKind::Root && (offset < c.start || offset >= c.end) {
            return None;
        }
        let (mut pos, mut ord) = c
            .checkpoint_for_offset(offset)
            .map(|ck| (ck.offset, ck.ordinal))?;
        if let Some(h) = hint
            && h.start > pos
            && h.start <= offset
        {
            (pos, ord) = (h.start, h.ordinal);
        }
        let ctx = self.context(c.kind);
        let mut best: Option<ChildInfo> = None;
        let mut want = SMALL_WANT;
        loop {
            let (w, tape) = match self.siblings_small(pos, ctx, want) {
                Some(small) => small,
                None => self.siblings_adaptive(pos, ctx, want),
            };
            want = (want * 4).min(SCAN_BATCH);
            for i in tape.top_level() {
                let start = tape.start(i)?;
                if start > offset {
                    return best.filter(|b| self.contains(b, offset, Some(start)));
                }
                best = self.info(w.bytes(), &tape, i, ord);
                ord += 1;
            }
            let end = (c.kind != ContainerKind::Root).then_some(c.end);
            match (tape.stop, tape.resume) {
                (Stop::Count | Stop::Budget, Some(r)) if r > pos => pos = r,
                (Stop::Complete, _) => return best.filter(|b| self.contains(b, offset, end)),
                _ => match checkpoint_exactly(c, ord, pos) {
                    Some(o) if o > offset => {
                        return best.filter(|b| self.contains(b, offset, Some(o)));
                    }
                    Some(o) => pos = o,
                    None => match self.skip_gap(&tape, c.end) {
                        Some(o) if o > offset => {
                            return best.filter(|b| self.contains(b, offset, Some(o)));
                        }
                        Some(o) if o > pos => pos = o,
                        _ => return best.filter(|b| self.contains(b, offset, end)),
                    },
                },
            }
        }
    }

    fn contains(&self, info: &ChildInfo, offset: u64, upper: Option<u64>) -> bool {
        if let Some(c) = info.big.and_then(|b| self.ix.container(b)) {
            return offset < c.end;
        }
        upper.is_none_or(|u| offset < u)
    }

    fn locate_in_small(&self, start: u64, offset: u64, path: &mut Vec<ChildInfo>) {
        let (w, tape) = self.small_tape(start);
        let mut node = 0usize;
        loop {
            let mut hit = None;
            for (ord, i) in tape.children(node).enumerate() {
                let Some(s) = tape.start(i) else { break };
                if s > offset {
                    break;
                }
                if offset < tape.subtree_end(i) {
                    hit = Some((ord, i));
                }
            }
            let Some((ord, i)) = hit else { return };
            let Some(info) = self.info(w.bytes(), &tape, i, ord as u64) else {
                return;
            };
            path.push(info);
            if !info.kind.is_container() {
                return;
            }
            node = i;
        }
    }

    pub fn value_end(&self, info: &ChildInfo) -> u64 {
        if let Some(c) = info.big.and_then(|b| self.ix.container(b)) {
            return c.end.min(self.src.len());
        }
        if info.kind.is_container() {
            return self.small_tape(info.value).1.end;
        }
        info.value + info.n
    }

    pub fn json_path(&self, path: &[ChildInfo]) -> String {
        let mut s = String::from("$");
        let single_root =
            self.ix.format == Format::Json && self.ix.root().map_or(0, |c| c.child_count) <= 1;
        for (depth, step) in path.iter().enumerate() {
            if depth == 0 {
                if !single_root {
                    s.push_str(&format!("[{}]", step.ordinal));
                }
                continue;
            }
            match step.key {
                Some(k) => {
                    let w = self.src.window(k, 4096 * 4);
                    s.push_str(&key_segment(&decode_string(w.bytes(), k, 4096).0));
                }
                None => s.push_str(&format!("[{}]", step.ordinal)),
            }
        }
        s
    }
}
#[cfg(test)]
mod tests;

fn checkpoint_exactly(c: &BigContainer, ordinal: u64, after: u64) -> Option<u64> {
    let i = c
        .checkpoints
        .binary_search_by_key(&ordinal, |ck| ck.ordinal)
        .ok()?;
    c.checkpoints
        .get(i)
        .map(|ck| ck.offset)
        .filter(|&offset| offset > after)
}
