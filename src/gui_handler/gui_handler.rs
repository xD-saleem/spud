use std::ops::Add;

use cxx_qt_lib::QString;

use crate::{
    json_viewer_engine::JsonViewerEngine,
    types::types::{
        JsonNode, ModelRow,
        NodeType::{Array, Object, Value},
    },
};

pub struct GuiHandlerRust {
    pub engine: JsonViewerEngine,
    pub rows: Vec<ModelRow>,
    pub search_keyword: QString,
}

impl Default for GuiHandlerRust {
    fn default() -> Self {
        Self {
            engine: JsonViewerEngine::new(),
            search_keyword: "".into(),
            rows: vec![],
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

    pub fn search(&mut self, keyword: &str) {
        println!("Starting search...");

        let results_channel = self.engine.search_keyword(keyword, true);

        println!("Search is running in the background. Querying results as they arrive:");

        while let Ok(found_index) = results_channel.recv() {
            println!("Found match at index: {:?}", found_index.match_start);
        }
        println!("All matching results processed.");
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
