use super::{COPY_LIMIT, JsonViewerEngine, MAX_VISIBLE_ROWS};
use crate::json_viewer_engine::navigation::tree::lines::{Layout, Part, Rendered, TOKEN_CAP};

#[derive(Clone, Debug)]
pub struct PrettyRow {
    pub offset: u64,
    pub content: Rendered,
}

impl JsonViewerEngine {
    /// Exact pretty-printed line count, available after indexing.
    pub fn pretty_count(&self) -> u64 {
        self.nav().text_line_count(Layout::default()).unwrap_or(0)
    }

    /// Only materialize the requested viewport. The index supplies line counts
    /// and checkpoints so distant pages do not require formatting all prior rows.
    pub fn pretty_visible(&mut self, top: u64, count: usize) -> Vec<PrettyRow> {
        let count = count.min(MAX_VISIBLE_ROWS);
        if let Some((r, n, rows)) = &self.pretty_cache
            && (*r, *n) == (top, count)
        {
            return rows.clone();
        }
        if top >= self.pretty_count() {
            return Vec::new();
        }
        let nav = self.nav();
        let rows: Vec<_> = nav
            .text_lines(top, Layout::default())
            .take(count)
            .map(|line| {
                let offset = if line.part == Part::Close {
                    nav.value_end(&line.info).saturating_sub(1)
                } else {
                    line.info.start
                };
                PrettyRow {
                    offset,
                    content: nav.render_line(&line, TOKEN_CAP),
                }
            })
            .collect();
        drop(nav);
        self.record_first_rows(!rows.is_empty());
        self.pretty_cache = Some((top, count, rows.clone()));
        rows
    }

    pub fn pretty_locate(&self, offset: u64) -> Option<u64> {
        self.nav()
            .text_line_at(offset, Layout::default(), None)
            .map(|(line, _)| line)
    }

    pub fn copy_pretty_row(&mut self, row: u64) -> Option<String> {
        let r = self.pretty_visible(row, 1).into_iter().next()?;
        if r.content.depth.saturating_mul(2) > COPY_LIMIT as usize {
            return None;
        }
        Some(r.content.text())
    }
}
