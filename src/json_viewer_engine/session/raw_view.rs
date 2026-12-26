use super::{COPY_LIMIT, JsonViewerEngine, MAX_VISIBLE_ROWS};
use crate::json_viewer_engine::presentation::raw_lines::{TextLayout, TextRow};

impl JsonViewerEngine {
    /// Initialise the text layout only when requested.
    pub fn enable_text(&mut self) {
        if self.text_layout.is_none() {
            self.text_layout = Some(TextLayout::new(&self.source, &self.skeleton));
        }
    }

    pub fn disable_text(&mut self) {
        self.text_layout = None;
        self.text_cache = None;
    }

    pub fn text_count(&self) -> u64 {
        self.text_layout.as_ref().map_or(0, TextLayout::count)
    }

    pub fn text_visible(
        &mut self,
        top: u64,
        count: usize,
        column: u64,
        width: u64,
    ) -> Vec<TextRow> {
        self.enable_text();
        let count = count.min(MAX_VISIBLE_ROWS);
        if let Some((r, n, c, w, rows)) = &self.text_cache
            && (*r, *n, *c, *w) == (top, count, column, width)
        {
            return rows.clone();
        }
        let rows = self.text_layout.as_ref().map_or_else(Vec::new, |layout| {
            layout.visible(&self.source, &self.skeleton, top, count, column, width)
        });
        self.record_first_rows(!rows.is_empty());
        self.text_cache = Some((top, count, column, width, rows.clone()));
        rows
    }

    pub fn text_locate(&self, offset: u64) -> Option<(u64, u64)> {
        self.text_layout
            .as_ref()?
            .locate(&self.source, &self.skeleton, offset)
    }

    pub fn copy_text_row(&self, row: u64) -> Option<String> {
        let rows = self
            .text_layout
            .as_ref()?
            .visible(&self.source, &self.skeleton, row, 1, 0, 1);
        let r = rows.first()?;
        if r.end.saturating_sub(r.start) > COPY_LIMIT {
            return None;
        }
        Some(String::from_utf8_lossy(&self.source.read_range(r.start, r.end)).into_owned())
    }
}
