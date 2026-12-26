use super::JsonViewerEngine;
use crate::json_viewer_engine::{
    CoreError, IndexConfig,
    indexing::catalog::{Skeleton, spawn_index_file},
    navigation::row_map::RowModel,
    storage::{
        bytes::ByteSource,
        file::{Content, Mode, Source, detect_format, sniff_content},
    },
};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::Path,
    time::Instant,
};

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("The file doesn't exist.")]
    NotFound,
    #[error("Choose a regular JSON file")]
    NotRegularFile,
    #[error("The file is empty")]
    EmptyFile,
    #[error("Only UTF-8 JSON and JSONL / NDJSON are supported")]
    UnsupportedContent,
    #[error("{0}")]
    Core(#[source] CoreError),
}

impl From<io::Error> for OpenError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::NotFound {
            Self::NotFound
        } else {
            Self::Core(CoreError::Io(error))
        }
    }
}

impl From<CoreError> for OpenError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::Io(error) => Self::from(error),
            other => Self::Core(other),
        }
    }
}

impl JsonViewerEngine {
    /// Compatibility entry point for existing frontend and headless callers.
    pub fn open(path: &Path, mode: Mode) -> Result<Self, String> {
        Self::open_checked(path, mode).map_err(|error| error.to_string())
    }

    /// Open a document with errors classified for presentation by the frontend.
    pub fn open_checked(path: &Path, mode: Mode) -> Result<Self, OpenError> {
        let opened_at = Instant::now();
        if !std::fs::metadata(path)?.is_file() {
            return Err(OpenError::NotRegularFile);
        }
        let source = Source::open(path, mode)?;
        if source.is_empty() {
            return Err(OpenError::EmptyFile);
        }
        let head = source.window(0, 1 << 20);
        let prefix = head.bytes().slice(0..1 << 20);
        if sniff_content(prefix) != Content::Text {
            return Err(OpenError::UnsupportedContent);
        }
        let format = detect_format(prefix, path.extension().and_then(|s| s.to_str()));
        drop(head);
        let config = IndexConfig::new(format);
        let skeleton = Skeleton::empty(format, source.len(), config.line_stride);
        let index = spawn_index_file(path, source.len(), config.clone(), || {})?;
        Ok(Self {
            path: path.to_path_buf(),
            source,
            config,
            skeleton,
            index: Some(index),
            error: None,
            indexed_after: None,
            first_rows_after: None,
            opened_at,
            rows: RowModel::new(0),
            expanded: HashMap::new(),
            growing: HashSet::new(),
            hidden_root: false,
            root_decided: false,
            cache: None,
            pretty_cache: None,
            text_layout: None,
            text_cache: None,
        })
    }
}
