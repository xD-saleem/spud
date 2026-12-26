use super::{JsonViewerEngine, MAX_VISIBLE_ROWS};
use crate::json_viewer_engine::{
    Format,
    navigation::{
        row_map::RowModel,
        tree::{ChildInfo, NodeRef, lines::Tok},
    },
    storage::bytes::ByteSource,
    syntax::{
        strings::{decode_string, raw_slice},
        value_window::Kind,
    },
};

const PREVIEW_BYTES: usize = 512;

#[derive(Clone, Debug)]
pub struct VisibleRow {
    pub path: Vec<u64>,
    pub depth: usize,
    /// Human-readable label retained for headless callers.
    pub label: String,
    /// Byte offsets in label for the key and value. They are UTF-8 boundaries.
    pub key_end: usize,
    pub value_start: usize,
    pub value_kind: Tok,
    pub expandable: bool,
    pub expanded: bool,
    pub growing: bool,
}

impl VisibleRow {
    pub fn key(&self) -> &str {
        self.label.get(..self.key_end).unwrap_or("")
    }
    pub fn value(&self) -> &str {
        self.label.get(self.value_start..).unwrap_or("")
    }
}

impl JsonViewerEngine {
    pub fn row_count(&self) -> u64 {
        self.rows
            .row_count()
            .saturating_sub(u64::from(self.hidden_root))
    }

    pub(super) fn refresh_rows(&mut self) {
        let count = self.skeleton.root().map_or(0, |c| c.child_count);
        self.rows.set_count(&[], count);
        // A partial small container can become a big indexed container later.
        let updates: Vec<_> = self
            .expanded
            .iter()
            .filter_map(|(path, &reference)| match reference {
                NodeRef::Small(start) => self
                    .skeleton
                    .big_at(start)
                    .map(|i| (path.clone(), NodeRef::Big(i))),
                NodeRef::Big(_) if self.growing.contains(path) => Some((path.clone(), reference)),
                _ => None,
            })
            .collect();
        for (path, reference) in updates {
            if self.rows.is_expanded(&path) {
                let count = self.nav().child_count(reference);
                self.rows.set_count(&path, count);
                self.expanded.insert(path.clone(), reference);
                if matches!(reference, NodeRef::Big(i) if self.skeleton.container(i).is_some_and(|c| c.is_open()))
                {
                    self.growing.insert(path);
                } else {
                    self.growing.remove(&path);
                }
            } else {
                self.expanded.remove(&path);
                self.growing.remove(&path);
            }
        }
        // Original Spud hides the outer object/array and displays its children.
        // NDJSON retains one visible root row per record.
        if !self.root_decided && self.config.format == Format::Json && count > 0 {
            let first = self.nav().child(NodeRef::Big(0), 0);
            if let Some(info) = first {
                if let Some(reference) = info.node_ref() {
                    self.hidden_root = true;
                    self.root_decided = true;
                    self.expand_ref(&[0], reference);
                } else if !info.partial {
                    self.root_decided = true;
                }
            }
        }
    }

    fn parent_ref(&self, path: &[u64]) -> Option<NodeRef> {
        if path.is_empty() {
            return Some(NodeRef::Big(0));
        }
        if let Some(&r) = self.expanded.get(path) {
            return Some(r);
        }
        self.nav().resolve(path)?.last()?.node_ref()
    }

    pub(super) fn expand_ref(&mut self, path: &[u64], reference: NodeRef) {
        let count = self.nav().child_count(reference);
        if self.rows.expand(path, count) {
            self.expanded.insert(path.to_vec(), reference);
            if matches!(reference, NodeRef::Big(i) if self.skeleton.container(i).is_some_and(|c| c.is_open()))
            {
                self.growing.insert(path.to_vec());
            }
            self.cache = None;
        }
    }

    pub fn toggle(&mut self, path: &[u64]) {
        if self.hidden_root && path == [0] {
            return;
        }
        if self.rows.is_expanded(path) {
            self.rows.collapse(path);
            self.expanded.retain(|p, _| !p.starts_with(path));
            self.growing.retain(|p| !p.starts_with(path));
            self.cache = None;
        } else if let Some(reference) = self.parent_ref(path) {
            self.expand_ref(path, reference);
        }
    }

    pub fn expand(&mut self, path: &[u64]) {
        if !self.rows.is_expanded(path) {
            self.toggle(path);
        }
    }
    pub fn collapse(&mut self, path: &[u64]) {
        if self.rows.is_expanded(path) {
            self.toggle(path);
        }
    }
    pub fn collapse_all(&mut self) {
        let count = self.skeleton.root().map_or(0, |c| c.child_count);
        self.rows = RowModel::new(count);
        self.expanded.clear();
        self.growing.clear();
        self.hidden_root = false;
        self.root_decided = false;
        self.refresh_rows();
        self.cache = None;
    }

    pub fn row_of(&self, path: &[u64]) -> Option<u64> {
        self.rows
            .row_of(path)?
            .checked_sub(u64::from(self.hidden_root))
    }
    pub fn path_at(&self, row: u64) -> Option<Vec<u64>> {
        self.rows
            .resolve(row.checked_add(u64::from(self.hidden_root))?)
    }

    /// Fetch only the visible row range, batching consecutive siblings.
    /// Stores no metadata for collapsed or previously scrolled-past nodes.
    pub fn visible(&mut self, top: u64, count: usize) -> Vec<VisibleRow> {
        // Bound accidental caller requests too.
        let count = count.min(MAX_VISIBLE_ROWS);
        if let Some((old_top, old_count, rows)) = &self.cache
            && *old_top == top
            && *old_count == count
        {
            return rows.clone();
        }
        let root_offset = u64::from(self.hidden_root);
        let mut row = top.saturating_add(root_offset);
        let end = row.saturating_add(count as u64).min(self.rows.row_count());
        let mut result = Vec::with_capacity(count);
        let nav = self.nav();
        while row < end {
            let Some(path) = self.rows.resolve(row) else {
                break;
            };
            let Some((&ordinal, parent)) = path.split_last() else {
                break;
            };
            let Some(reference) = self.parent_ref(parent) else {
                break;
            };
            let run = self.visible_sibling_count(parent, ordinal, end - row);
            let children = nav.children(reference, ordinal, run as usize);
            if children.is_empty() {
                break;
            }
            for info in children {
                let visible = self.visible_row(parent, &info);
                let expanded = visible.expanded;
                result.push(visible);
                row += 1;
                if expanded {
                    break;
                }
            }
        }
        drop(nav);
        self.record_first_rows(!result.is_empty());
        self.cache = Some((top, count, result.clone()));
        result
    }

    fn visible_sibling_count(&self, parent: &[u64], ordinal: u64, remaining: u64) -> u64 {
        if remaining <= 1 {
            return remaining;
        }
        let mut path = parent.to_vec();
        path.push(ordinal);
        for count in 1..remaining {
            path[parent.len()] = ordinal + (count - 1);
            if self.rows.is_expanded(&path) {
                return count;
            }
        }
        remaining
    }

    fn visible_row(&self, parent: &[u64], info: &ChildInfo) -> VisibleRow {
        let mut path = parent.to_vec();
        path.push(info.ordinal);
        let expanded = self.rows.is_expanded(&path);
        let (label, key_end, value_start) = self.label(info, &path);
        VisibleRow {
            depth: path.len().saturating_sub(1 + usize::from(self.hidden_root)),
            label,
            key_end,
            value_start,
            path,
            value_kind: match info.kind {
                Kind::Object | Kind::Array => Tok::Punct,
                Kind::String => Tok::Str,
                Kind::Number => Tok::Num,
                Kind::True | Kind::False | Kind::Null => Tok::Lit,
                _ => Tok::Invalid,
            },
            expandable: info.kind.is_container(),
            expanded,
            growing: info
                .big
                .and_then(|i| self.skeleton.container(i))
                .is_some_and(|c| c.is_open()),
        }
    }

    fn label(&self, info: &ChildInfo, path: &[u64]) -> (String, usize, usize) {
        let key = if let Some(key) = info.key {
            let window = self.source.window(key, PREVIEW_BYTES * 4);
            let (text, cut) = decode_string(window.bytes(), key, PREVIEW_BYTES);
            format!("{}{}", single_line(&text), if cut { "…" } else { "" })
        } else if self.config.format == Format::Json && path.len() == 1 {
            "$".to_owned()
        } else {
            format!("[{}]", info.ordinal)
        };
        let value = match info.kind {
            Kind::Object => "{…}".into(),
            Kind::Array => "[…]".into(),
            Kind::String => {
                let window = self.source.window(info.value, PREVIEW_BYTES * 4);
                let (text, cut) = decode_string(window.bytes(), info.value, PREVIEW_BYTES);
                format!("\"{}{}\"", single_line(&text), if cut { "…" } else { "" })
            }
            _ => {
                let window = self.source.window(info.value, PREVIEW_BYTES);
                format!(
                    "{}{}",
                    raw_slice(window.bytes(), info.value, info.n, PREVIEW_BYTES),
                    if info.partial || info.n > PREVIEW_BYTES as u64 {
                        "…"
                    } else {
                        ""
                    }
                )
            }
        };
        let key_end = key.len();
        (format!("{key} : {value}"), key_end, key_end + 3)
    }
}

fn single_line(text: &str) -> String {
    text.replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}
