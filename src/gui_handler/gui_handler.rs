use std::{ops::Add, path::PathBuf, sync::mpsc::Receiver, time::Duration};

use cxx_qt_lib::QString;
use url::Url;

use crate::{
    json_viewer_engine::JsonViewerEngine,
    types::types::{
        self,
        NodeType::{Array, Object, Value},
    },
};
use std::time::Instant;

pub struct GuiHandlerRust {
    pub engine: JsonViewerEngine,
    pub rows: Vec<types::ModelRow>,
    pub found_keywords: Vec<types::SearchHit>,
    pub search_keyword: QString,
    pub current_search_index: Option<usize>,
    pub highlighted_row: Option<usize>,
    pub is_insensitive: bool,
    pub active_search: Option<Receiver<types::SearchMessage>>,
    pub load_time: Option<Duration>,
}

impl Default for GuiHandlerRust {
    fn default() -> Self {
        Self {
            engine: JsonViewerEngine::new(),
            search_keyword: "".into(),
            found_keywords: Vec::new(),
            rows: vec![],
            highlighted_row: None,
            current_search_index: None,
            is_insensitive: false,
            active_search: None,
            load_time: None,
        }
    }
}

impl GuiHandlerRust {
    pub fn insert_row(&mut self, index: usize, row: types::ModelRow) {
        self.rows.insert(index, row);
    }
    pub fn search_kewyord_search(&mut self, search_keyword: &QString) {
        self.search_keyword = search_keyword.clone();
    }

    pub fn set_insensitive(&mut self, is_insensitive: bool) {
        self.is_insensitive = is_insensitive;
    }

    pub fn remove_rows(&mut self, start_index: usize, end_index: usize) {
        self.rows.drain(start_index..end_index);
    }

    pub fn mark_as_expanded(&mut self, index: usize, expanded: bool) {
        self.rows[index].expanded = expanded
    }

    pub fn mark_as_search_hit(&mut self, index: usize, hit: bool) {
        self.rows[index].search_hit = hit
    }

    pub fn set_highlighted_row(&mut self, row: Option<usize>) {
        self.highlighted_row = row;
    }

    pub fn set_current_search_index(&mut self, row: Option<usize>) {
        self.current_search_index = row;
    }

    pub fn search(&mut self, keyword: &str) {
        self.found_keywords.clear();

        let rx = self
            .engine
            .search_keyword(keyword.to_string(), self.is_insensitive);

        self.active_search = Some(rx);
    }

    pub fn process_search_results(&mut self) -> (bool, bool) {
        let Some(rx) = self.active_search.as_ref() else {
            return (false, false);
        };

        let mut got_result = false;
        let mut is_finished = false;

        loop {
            match rx.try_recv() {
                Ok(types::SearchMessage::Hit(hit)) => {
                    self.found_keywords.push(hit);
                    got_result = true;
                }

                Ok(types::SearchMessage::Finished) => {
                    is_finished = true;
                    break;
                }

                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    break;
                }

                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    is_finished = true;
                    break;
                }
            }
        }

        if is_finished {
            self.active_search = None;
        }

        println!("length of found keywords: {}", self.found_keywords.len());

        (got_result, is_finished)
    }

    pub fn build_label(&self, node: &types::JsonNode) -> QString {
        let mut label;
        if node.array_index >= 0 {
            label = QString::from(format!("[{}]", node.array_index));
        } else {
            let key_view = self.engine.key(node);
            //TODO add validation
            label = QString::from(key_view);
        }

        match node.node_type {
            Object => {
                label = label.add(QString::from(" : {...}"));
            }

            Array => {
                label = label.add(QString::from(" : [...]"));
            }

            Value => {
                let value_view = self.engine.value(node);

                label = label.add(QString::from(format!(" : {}", value_view)));
            }
        }

        label
    }

    pub fn get_file_size(&mut self) -> usize {
        self.engine.file_size()
    }

    pub fn get_file_loaded_duration(&mut self) -> Option<Duration> {
        self.load_time
    }

    pub fn load_file(&mut self, file_url: String) -> Result<(), String> {
        let start = Instant::now();

        let path_buf = Url::parse(&file_url)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .unwrap_or_else(|| PathBuf::from(&file_url));

        let clean_path_str = path_buf.to_str().ok_or("Invalid Unicode in file path")?;

        println!("Loading clean file path: {}", clean_path_str);

        self.engine.load_file(clean_path_str)?;

        let nodes = self
            .engine
            .discover_roots()
            .map_err(|e| format!("Failed to discover roots: {e}"))?;

        println!("Discovered {} root node(s)", nodes.len());

        for node in nodes {
            let display_label = self.build_label(&node);
            let has_children = node.node_type != Value;
            let depth = node.depth;

            self.rows.push(types::ModelRow {
                node,
                display_label,
                has_children,
                expanded: false,
                search_hit: false,
                depth,
            });
        }

        let duration = start.elapsed();

        self.load_time = Some(duration);

        println!(
            "File loaded successfully! Size: {} bytes and loaded in {:.2} ms",
            self.engine.file_size(),
            duration.as_secs_f64() * 1000.0
        );

        Ok(())
    }
}
