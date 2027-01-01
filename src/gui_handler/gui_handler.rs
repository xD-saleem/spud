//! Qt-independent viewport state. The JSON engine is shared unchanged with Spud-GUI.
use crate::json_viewer_engine::{
    JsonViewerEngine,
    navigation::tree::lines::Tok,
    query::matcher::{Scope, SearchEvent, SearchHandle, SearchQuery, spawn_search},
    storage::file::Mode,
};
use std::path::Path;

const MAX_HITS: usize = 50_000;
const MAX_VISIBLE_ROWS: usize = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Tree,
    Text,
    Raw,
}

impl ViewMode {
    fn slot(self) -> usize {
        self as usize
    }
    pub fn from_index(index: i32) -> Self {
        match index {
            1 => Self::Text,
            2 => Self::Raw,
            _ => Self::Tree,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModelRow {
    pub ordinal: u64,
    pub number: String,
    pub label: String,
    pub spans: Vec<(Tok, String)>,
    pub depth: usize,
    pub expandable: bool,
    pub expanded: bool,
    pub search_hit: bool,
}

pub struct GuiHandlerRust {
    pub engine: Option<JsonViewerEngine>,
    pub rows: Vec<ModelRow>,
    pub top: u64,
    pub visible: usize,
    pub mode: ViewMode,
    pub dark: bool,
    pub insensitive: bool,
    pub message: String,
    pub query: String,
    saved_tops: [u64; 3],
    selected: Option<Vec<u64>>,
    hit_path: Option<Vec<u64>>,
    text_selected: Option<u64>,
    hit_row: Option<u64>,
    location: String,
    text_column: u64,
    text_width: u64,
    search: Option<SearchHandle>,
    hits: Vec<u64>,
    current_hit: Option<usize>,
    total_hits: u64,
    search_scanned: u64,
    pending_hit: Option<u64>,
}

impl Default for GuiHandlerRust {
    fn default() -> Self {
        Self {
            engine: None,
            rows: Vec::new(),
            top: 0,
            visible: 1,
            mode: ViewMode::Tree,
            dark: true,
            insensitive: false,
            message: String::new(),
            query: String::new(),
            saved_tops: [0; 3],
            selected: None,
            hit_path: None,
            text_selected: None,
            hit_row: None,
            location: String::new(),
            text_column: 0,
            text_width: 80,
            search: None,
            hits: Vec::new(),
            current_hit: None,
            total_hits: 0,
            search_scanned: 0,
            pending_hit: None,
        }
    }
}

impl GuiHandlerRust {
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        // The old document stays available if opening the new file fails.
        let mut doc =
            JsonViewerEngine::open_checked(path, Mode::Mmap).map_err(|e| e.to_string())?;
        if self.mode == ViewMode::Raw {
            doc.enable_text();
        }
        self.clear_document();
        self.engine = Some(doc);
        Ok(())
    }

    pub fn clear_document(&mut self) {
        self.search = None;
        self.engine = None;
        self.top = 0;
        self.saved_tops = [0; 3];
        self.selected = None;
        self.text_selected = None;
        self.location.clear();
        self.text_column = 0;
        self.message.clear();
        self.clear_search();
    }

    fn clear_search(&mut self) {
        self.search = None;
        self.hits.clear();
        self.current_hit = None;
        self.total_hits = 0;
        self.search_scanned = 0;
        self.pending_hit = None;
        self.query.clear();
        self.hit_path = None;
        self.hit_row = None;
    }

    pub fn busy(&self) -> bool {
        self.engine.as_ref().is_some_and(JsonViewerEngine::indexing) || self.search.is_some()
    }

    pub fn count(&self) -> u64 {
        self.engine.as_ref().map_or(0, |d| match self.mode {
            ViewMode::Tree => d.row_count(),
            ViewMode::Text => d.pretty_count(),
            ViewMode::Raw => d.text_count(),
        })
    }

    pub fn max_top(&self) -> u64 {
        self.count().saturating_sub(self.visible as u64)
    }

    pub fn set_viewport(&mut self, visible: usize, width: u64) {
        self.visible = visible.clamp(1, MAX_VISIBLE_ROWS);
        self.text_width = width.clamp(16, 4096);
        self.top = self.top.min(self.max_top());
    }

    pub fn selected_row(&self) -> Option<u64> {
        match self.mode {
            ViewMode::Tree => self.engine.as_ref()?.row_of(self.selected.as_ref()?),
            _ => self.text_selected,
        }
    }

    pub fn selected_local(&self) -> i32 {
        self.selected_row()
            .and_then(|row| row.checked_sub(self.top))
            .filter(|&row| row < self.rows.len() as u64)
            .map_or(-1, |row| row as i32)
    }

    pub fn path(&self) -> String {
        if self.mode != ViewMode::Tree {
            return self.location.clone();
        }
        self.engine
            .as_ref()
            .zip(self.selected.as_ref())
            .map_or_else(|| "$".into(), |(d, p)| d.json_path(p))
    }

    pub fn select(&mut self, row: u64) {
        if row >= self.count() {
            return;
        }
        let Some(d) = self.engine.as_mut() else {
            return;
        };
        match self.mode {
            ViewMode::Tree => self.selected = d.path_at(row),
            ViewMode::Text => {
                if let Some(info) = d.pretty_visible(row, 1).into_iter().next() {
                    self.text_selected = Some(row);
                    self.location = format!("Line {} · source byte {}", row + 1, info.offset);
                }
            }
            ViewMode::Raw => {
                if let Some(info) = d.text_visible(row, 1, 0, 1).into_iter().next() {
                    self.text_selected = Some(row);
                    self.location = format!("Line {} · byte {}", info.line + 1, info.start);
                }
            }
        }
        if row < self.top {
            self.top = row;
        }
        if row >= self.top.saturating_add(self.visible as u64) {
            self.top = row.saturating_add(1).saturating_sub(self.visible as u64);
        }
        self.top = self.top.min(self.max_top());
    }

    pub fn select_local(&mut self, row: i32) {
        if let Ok(index) = usize::try_from(row) {
            if let Some(row) = self.rows.get(index) {
                self.select(row.ordinal);
            }
        }
    }

    pub fn step(&mut self, delta: i64) {
        if self.count() == 0 {
            return;
        }
        let row = self
            .selected_row()
            .map_or(self.top, |r| r.saturating_add_signed(delta));
        self.select(row.min(self.count() - 1));
    }

    pub fn scroll(&mut self, delta: i64) {
        self.top = self.top.saturating_add_signed(delta).min(self.max_top());
    }

    pub fn set_top(&mut self, top: u64) {
        self.top = top.min(self.max_top());
    }

    pub fn expand_local(&mut self, row: i32, expand: bool) {
        if self.mode != ViewMode::Tree {
            self.pan(if expand { 1 } else { -1 });
            return;
        }
        self.select_local(row);
        if let (Some(d), Some(p)) = (&mut self.engine, &self.selected) {
            if expand {
                d.expand(p);
            } else {
                d.collapse(p);
            }
        }
        self.top = self.top.min(self.max_top());
    }

    pub fn expand_selected(&mut self, expand: bool) {
        if self.mode != ViewMode::Tree {
            self.pan(if expand { 1 } else { -1 });
            return;
        }
        if let (Some(d), Some(p)) = (&mut self.engine, &self.selected) {
            if expand {
                d.expand(p);
            } else {
                d.collapse(p);
            }
        }
        self.top = self.top.min(self.max_top());
    }

    pub fn collapse_all(&mut self) {
        if let Some(d) = &mut self.engine {
            d.collapse_all();
        }
        self.selected = None;
        self.hit_path = None;
        self.top = 0;
    }

    pub fn switch_view(&mut self, mode: ViewMode) {
        if mode == self.mode {
            return;
        }
        self.saved_tops[self.mode.slot()] = self.top;
        self.mode = mode;
        self.top = self.saved_tops[mode.slot()];
        self.text_selected = None;
        self.hit_row = None;
        self.location.clear();
        self.text_column = 0;
        if let Some(d) = &mut self.engine {
            if mode == ViewMode::Raw {
                d.enable_text();
            } else {
                d.disable_text();
            }
        }
        self.pending_hit = self.current_hit.and_then(|i| self.hits.get(i)).copied();
        self.reveal_pending();
        self.top = self.top.min(self.max_top());
    }

    pub fn reset_column(&mut self) {
        self.text_column = 0;
    }
    pub fn text_column(&self) -> u64 {
        self.text_column
    }

    pub fn pan(&mut self, dir: i64) {
        self.text_column = self
            .text_column
            .saturating_add_signed(dir * (self.text_width / 2).max(1) as i64)
            .min(65536);
    }

    pub fn copy(&mut self, what: &str) -> Option<String> {
        let d = self.engine.as_mut()?;
        match self.mode {
            ViewMode::Tree => {
                let path = self.selected.as_ref()?;
                match what {
                    "key" => d.copy_key(path),
                    "value" => d.copy_value(path),
                    _ => Some(d.json_path(path)),
                }
            }
            _ if what == "path" => self.text_selected.map(|_| self.location.clone()),
            ViewMode::Text => d.copy_pretty_row(self.text_selected?),
            ViewMode::Raw => d.copy_text_row(self.text_selected?),
        }
    }

    pub fn begin_search(&mut self, query: &str) {
        self.clear_search();
        self.message.clear();
        if query.is_empty() {
            return;
        }
        let Some(d) = &self.engine else {
            return;
        };
        self.query = query.to_owned();
        match spawn_search(
            &d.path,
            d.size(),
            SearchQuery {
                text: self.query.clone(),
                case_insensitive: self.insensitive,
                scope: Scope::All,
            },
            MAX_HITS,
            || {},
        ) {
            Ok(handle) => self.search = Some(handle),
            Err(e) => self.message = e.to_string(),
        }
    }

    pub fn next_hit(&mut self, direction: i64) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let i = match self.current_hit {
            None if direction < 0 => n - 1,
            None => 0,
            Some(i) if direction < 0 => (i + n - 1) % n,
            Some(i) => (i + 1) % n,
        };
        self.current_hit = Some(i);
        self.pending_hit = self.hits.get(i).copied();
        self.reveal_pending();
    }

    fn reveal_pending(&mut self) {
        let Some(hit) = self.pending_hit else {
            return;
        };
        let Some(d) = &mut self.engine else {
            return;
        };
        let reveal = match self.mode {
            ViewMode::Tree => d.reveal_offset(hit).map(|(row, path)| {
                self.selected = Some(path.clone());
                self.hit_path = Some(path);
                row
            }),
            ViewMode::Text => d.pretty_locate(hit).map(|row| {
                self.text_selected = Some(row);
                self.hit_row = Some(row);
                self.text_column = 0;
                self.location = format!("Line {} · source byte {}", row + 1, hit);
                row
            }),
            ViewMode::Raw => d.text_locate(hit).map(|(row, column)| {
                self.text_selected = Some(row);
                self.hit_row = Some(row);
                self.text_column = column.saturating_sub(self.text_width / 3).min(65536);
                self.location = format!(
                    "Line {} · byte {}",
                    d.skeleton.line_of(&d.source, hit).unwrap_or(0) + 1,
                    hit
                );
                row
            }),
        };
        if let Some(row) = reveal {
            self.top = row
                .saturating_sub(self.visible as u64 / 2)
                .min(self.max_top());
            self.pending_hit = None;
            self.message.clear();
        } else if !d.indexing() {
            self.pending_hit = None;
            self.message = "Match does not resolve to a visible row".into();
        }
    }

    /// Called on the Qt timer; bounded number of background events per tick.
    pub fn pump(&mut self) -> bool {
        let mut changed = self.engine.as_mut().is_some_and(|d| d.pump());
        let mut first_hit = false;
        let mut done = false;
        if let Some(handle) = &self.search {
            for _ in 0..16 {
                match handle.events.try_recv() {
                    Ok(SearchEvent::Hits(mut offsets)) => {
                        first_hit |= self.hits.is_empty() && !offsets.is_empty();
                        self.hits.append(&mut offsets);
                        self.total_hits = self.total_hits.max(self.hits.len() as u64);
                        changed = true;
                    }
                    Ok(SearchEvent::Progress { scanned }) => {
                        self.search_scanned = scanned;
                        changed = true;
                    }
                    Ok(SearchEvent::Done { total, .. }) => {
                        self.total_hits = total;
                        done = true;
                        break;
                    }
                    Ok(SearchEvent::Failed(e)) => {
                        self.message = e;
                        done = true;
                        break;
                    }
                    Err(crossbeam_channel::TryRecvError::Empty) => break,
                    Err(crossbeam_channel::TryRecvError::Disconnected) => {
                        done = true;
                        break;
                    }
                }
            }
        }
        if done {
            self.search = None;
            changed = true;
        }
        if first_hit && self.current_hit.is_none() {
            self.current_hit = Some(0);
            self.pending_hit = self.hits.first().copied();
        }
        if self.pending_hit.is_some() && changed {
            self.reveal_pending();
        }
        changed
    }

    pub fn search_label(&self) -> String {
        let current = self.current_hit.map_or(0, |i| i + 1);
        if self.search.is_some() {
            format!("{current}/{}…", self.total_hits)
        } else if self.total_hits > self.hits.len() as u64 {
            format!("{current}/{} ({} total)", self.hits.len(), self.total_hits)
        } else {
            format!("{current}/{}", self.total_hits)
        }
    }

    pub fn status(&self) -> String {
        let Some(d) = &self.engine else {
            return "SIZE —  ·  LOAD —".into();
        };
        if let Some(e) = &d.error {
            return format!("Index error: {e}");
        }
        let size = format!("{:.2} MiB", d.size() as f64 / 1_048_576.);
        let load = if d.indexing() {
            format!(
                "INDEX {:.1}%",
                d.skeleton.indexed_until as f64 * 100. / d.size().max(1) as f64
            )
        } else {
            format!(
                "LOAD {:.2}s",
                d.indexed_after.map_or(0., |t| t.as_secs_f64())
            )
        };
        let first = d.first_rows_after.map_or("—".into(), |t| {
            format!("{:.0}ms", t.as_secs_f64() * 1000.)
        });
        let search = if self.search.is_some() {
            format!(
                "  ·  SEARCH {:.1}%",
                self.search_scanned as f64 * 100. / d.size().max(1) as f64
            )
        } else {
            String::new()
        };
        format!(
            "SIZE {size}  ·  {load}  ·  FIRST {first}  ·  {} parse errors{search}",
            d.skeleton.error_count
        )
    }

    pub fn filename(&self) -> String {
        self.engine.as_ref().map_or("No file".into(), |d| {
            d.path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
    }

    pub fn refresh_rows(&mut self) {
        self.top = self.top.min(self.max_top());
        let Some(d) = &mut self.engine else {
            self.rows.clear();
            return;
        };
        self.rows = match self.mode {
            ViewMode::Tree => d
                .visible(self.top, self.visible)
                .into_iter()
                .enumerate()
                .map(|(i, r)| {
                    let ordinal = self.top + i as u64;
                    let mut spans = vec![
                        (Tok::Key, r.key().to_owned()),
                        (Tok::Punct, " : ".into()),
                        (r.value_kind, r.value().to_owned()),
                    ];
                    if r.growing {
                        spans.push((Tok::More, " …".into()));
                    }
                    ModelRow {
                        ordinal,
                        number: (ordinal + 1).to_string(),
                        label: r.label,
                        spans,
                        depth: r.depth.min(128),
                        expandable: r.expandable,
                        expanded: r.expanded,
                        search_hit: self.hit_path.as_ref() == Some(&r.path),
                    }
                })
                .collect(),
            ViewMode::Text => d
                .pretty_visible(self.top, self.visible)
                .into_iter()
                .enumerate()
                .map(|(i, r)| {
                    let ordinal = self.top + i as u64;
                    let mut spans = vec![(Tok::Punct, " ".repeat(r.content.depth.min(256) * 2))];
                    spans.extend(r.content.spans);
                    let mut skip = self.text_column as usize;
                    for (_, text) in &mut spans {
                        let mut n = skip.min(text.len());
                        while !text.is_char_boundary(n) {
                            n += 1;
                        }
                        skip = skip.saturating_sub(n);
                        text.drain(..n);
                    }
                    let label = spans.iter().map(|(_, t)| t.as_str()).collect::<String>();
                    ModelRow {
                        ordinal,
                        number: (ordinal + 1).to_string(),
                        label,
                        spans,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        search_hit: self.hit_row == Some(ordinal),
                    }
                })
                .collect(),
            ViewMode::Raw => d
                .text_visible(self.top, self.visible, self.text_column, self.text_width)
                .into_iter()
                .enumerate()
                .map(|(i, r)| {
                    let ordinal = self.top + i as u64;
                    let label = r.text.replace('\t', "    ").replace('\r', "␍");
                    ModelRow {
                        ordinal,
                        number: if r.continuation {
                            "↳".into()
                        } else {
                            (r.line + 1).to_string()
                        },
                        spans: vec![(Tok::Punct, label.clone())],
                        label,
                        depth: 0,
                        expandable: false,
                        expanded: false,
                        search_hit: self.hit_row == Some(ordinal),
                    }
                })
                .collect(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };

    fn testdata(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/testdata")
            .join(name)
    }

    fn wait_for(state: &mut GuiHandlerRust, condition: impl Fn(&GuiHandlerRust) -> bool) {
        let start = Instant::now();
        while !condition(state) {
            state.pump();
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "worker did not finish"
            );
            thread::sleep(Duration::from_millis(2));
        }
        state.refresh_rows();
    }

    fn loaded(name: &str) -> GuiHandlerRust {
        let mut state = GuiHandlerRust::default();
        state.set_viewport(32, 100);
        state.open(&testdata(name)).unwrap();
        wait_for(&mut state, |s| {
            s.engine.as_ref().is_some_and(|d| !d.indexing())
        });
        state
    }

    #[test]
    fn tree_expansion_and_copy_use_engine_paths() {
        let mut state = loaded("nested.json");
        let row = state.rows.iter().position(|r| r.expandable).unwrap();
        let before = state.count();
        state.expand_local(row as i32, true);
        state.refresh_rows();
        assert!(state.rows[row].expanded);
        assert!(state.count() > before);
        assert!(state.copy("path").unwrap().starts_with('$'));
        state.expand_local(row as i32, false);
        state.refresh_rows();
        assert_eq!(state.count(), before);
    }

    #[test]
    fn viewport_is_bounded_even_for_distant_rows() {
        let path = std::env::temp_dir().join(format!("spud-qt-array-{}.json", std::process::id()));
        let source = format!(
            "[{}]",
            (0..100_000)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        fs::write(&path, source).unwrap();
        let mut state = GuiHandlerRust::default();
        state.set_viewport(24, 90);
        state.open(&path).unwrap();
        wait_for(&mut state, |s| {
            s.engine.as_ref().is_some_and(|d| !d.indexing())
        });
        assert_eq!(state.count(), 100_000);
        state.select(99_999);
        state.refresh_rows();
        assert_eq!(state.rows.len(), 24);
        assert_eq!(state.rows.last().unwrap().number, "100000");
        assert_eq!(state.copy("value").as_deref(), Some("99999"));
        assert_eq!(state.selected_local(), 23);
        state.clear_document();
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn formatted_and_raw_views_use_same_document() {
        let mut state = loaded("nested.json");
        let tree_count = state.count();
        state.switch_view(ViewMode::Text);
        state.refresh_rows();
        assert!(state.count() > 0);
        assert!(!state.rows.is_empty());
        state.select(0);
        assert!(state.copy("value").is_some());
        state.switch_view(ViewMode::Raw);
        state.refresh_rows();
        assert!(state.count() > 0);
        state.select(0);
        assert!(state.copy("value").is_some());
        state.switch_view(ViewMode::Tree);
        assert_eq!(state.count(), tree_count);
    }

    #[test]
    fn search_reveals_match_and_wraps_in_both_directions() {
        let mut state = loaded("users.ndjson");
        state.begin_search("name");
        wait_for(&mut state, |s| s.search.is_none());
        assert!(!state.hits.is_empty());
        assert_eq!(state.current_hit, Some(0));
        assert!(state.selected_row().is_some());
        state.next_hit(-1);
        assert_eq!(state.current_hit, Some(state.hits.len() - 1));
        state.next_hit(1);
        assert_eq!(state.current_hit, Some(0));
    }

    #[test]
    fn failed_open_preserves_existing_document() {
        let mut state = loaded("obj.json");
        let old = state.count();
        assert!(state.open(&testdata("missing-file.json")).is_err());
        assert_eq!(state.count(), old);
        assert_eq!(state.filename(), "obj.json");
    }
}
