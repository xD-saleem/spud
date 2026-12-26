//! Read-only adaptation of jsonviewer's OpenDoc: progressive indexing and a
//! sparse, virtual row model. No full Vec of document nodes is constructed.

mod formatted;
mod opening;
mod raw_view;
mod selection;
mod tree;

pub use formatted::PrettyRow;
pub use opening::OpenError;
pub use tree::VisibleRow;

use crate::json_viewer_engine::{
    indexing::catalog::{IndexEvent, IndexHandle, Skeleton},
    navigation::{
        row_map::RowModel,
        tree::{Doc, NodeRef},
    },
    presentation::raw_lines::{TextLayout, TextRow},
    storage::{file::Source, options::IndexConfig},
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Duration, Instant},
};

const MAX_VISIBLE_ROWS: usize = 2048;
const COPY_LIMIT: u64 = 16 * 1024 * 1024;

pub struct JsonViewerEngine {
    pub path: PathBuf,
    pub source: Source,
    pub config: IndexConfig,
    pub skeleton: Skeleton,
    index: Option<IndexHandle>,
    pub error: Option<String>,
    pub indexed_after: Option<Duration>,
    pub first_rows_after: Option<Duration>,
    opened_at: Instant,
    rows: RowModel,
    expanded: HashMap<Vec<u64>, NodeRef>,
    growing: HashSet<Vec<u64>>,
    hidden_root: bool,
    root_decided: bool,
    cache: Option<(u64, usize, Vec<VisibleRow>)>,
    pretty_cache: Option<(u64, usize, Vec<PrettyRow>)>,
    text_layout: Option<TextLayout>,
    text_cache: Option<(u64, usize, u64, u64, Vec<TextRow>)>,
}

impl JsonViewerEngine {
    fn nav(&self) -> Doc<'_, Source> {
        Doc::new(&self.source, &self.skeleton, &self.config)
    }

    pub fn indexing(&self) -> bool {
        self.index.is_some()
    }

    pub fn size(&self) -> u64 {
        self.source.len()
    }

    /// Apply a bounded number of events each frame, never wait on the UI thread.
    pub fn pump(&mut self) -> bool {
        let Some(handle) = &self.index else {
            return false;
        };
        let mut events = Vec::new();
        let mut disconnected = false;
        for _ in 0..8 {
            match handle.events.try_recv() {
                Ok(event) => events.push(event),
                Err(crossbeam_channel::TryRecvError::Empty) => break,
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        let mut changed = false;
        let mut done = disconnected;
        for event in events {
            match event {
                IndexEvent::Delta(delta) => {
                    done |= delta.complete;
                    self.skeleton.apply(delta);
                    changed = true;
                }
                IndexEvent::Failed(error) => {
                    self.error = Some(error);
                    done = true;
                }
            }
        }
        if done {
            self.index = None;
            if self.skeleton.complete {
                self.indexed_after = Some(self.opened_at.elapsed());
            } else if self.error.is_none() {
                self.error = Some("Indexing stopped early".into());
            }
        }
        if changed {
            self.refresh_rows();
            self.cache = None;
            self.pretty_cache = None;
            if let Some(layout) = &mut self.text_layout {
                layout.update(&self.source, &self.skeleton);
                self.text_cache = None;
            }
        }
        changed || done
    }

    fn record_first_rows(&mut self, has_rows: bool) {
        if has_rows && self.first_rows_after.is_none() {
            self.first_rows_after = Some(self.opened_at.elapsed());
        }
    }
}

#[cfg(test)]
mod tests;
