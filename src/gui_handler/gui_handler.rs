use std::{ops::Add, sync::mpsc::Receiver};

use cxx_qt_lib::QString;

use crate::{
    json_viewer_engine::JsonViewerEngine,
    types::types::{
        self, JsonNode, ModelRow,
        NodeType::{Array, Object, Value},
    },
};
use std::sync::{Arc, Mutex};

pub struct GuiHandlerRust {
    pub engine: JsonViewerEngine,
    pub rows: Vec<ModelRow>,
    pub found_keywords: Arc<Mutex<Vec<types::SearchHit>>>,
    pub search_keyword: QString,
    pub current_search_index: usize,
    pub highlighted_row: usize,
}

impl Default for GuiHandlerRust {
    fn default() -> Self {
        Self {
            engine: JsonViewerEngine::new(),
            search_keyword: "".into(),
            found_keywords: Arc::new(Mutex::new(Vec::new())),
            rows: vec![],
            highlighted_row: 0,
            current_search_index: 0,
        }
    }
}

impl GuiHandlerRust {
    pub fn insert_row(&mut self, index: usize, row: ModelRow) {
        self.rows.insert(index, row);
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

    pub fn search(&mut self, keyword: &str) -> Vec<types::SearchHit> {
        self.found_keywords.lock().unwrap().clear();

        let rx = self.engine.search_keyword(keyword.to_string(), true);
        let found_keywords = Arc::clone(&self.found_keywords);

        let handle = std::thread::spawn(move || {
            while let Ok(hit) = rx.recv() {
                found_keywords.lock().unwrap().push(hit);
            }

            println!(
                "search finished, found: {}",
                found_keywords.lock().unwrap().len()
            );
        });

        handle.join().unwrap();

        //Should we clone here?
        self.found_keywords.lock().unwrap().clone()
    }

    pub fn build_label(&self, node: &JsonNode) -> QString {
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
    pub fn load_file(&mut self, file_url: String) -> Result<(), String> {
        let mut url = file_url.to_owned();
        if url.contains("file://") {
            url = file_url.replace("file://", "");
        }

        self.engine.load_file(&url)?;
        let nodes = self
            .engine
            .discover_roots()
            .map_err(|e| format!("Failed to discover roots: {e}"))?;

        println!("Discovered {} root node(s)", nodes.len());

        for node in nodes {
            let display_label = self.build_label(&node);
            let has_children = node.node_type != Value;
            let depth = node.depth;

            let r = ModelRow {
                node,
                display_label,
                raw_slice_text: "".into(),
                has_children,
                expanded: false,
                search_hit: false,
                depth,
            };

            self.rows.push(r);
        }

        println!(
            "File loaded successfully! Size: {} bytes",
            self.engine.file_size()
        );

        Ok(())
    }
}
