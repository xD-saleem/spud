use std::sync::{Arc, Mutex};

use crate::types::types::{JsonNode, NodeType};

pub struct ModelRow {
    pub node: JsonNode,
    pub display_label: String,
    pub raw_slice_text: String,
    pub depth: i32,
    pub has_children: bool,
    pub expanded: bool,
    pub search_hit: bool,
}

pub struct JsonModelRust {
    pub rows: Vec<ModelRow>,
    pub search_keyword: String,
    pub highlighted_row: Option<usize>,
}

impl Default for JsonModelRust {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            search_keyword: String::new(),
            highlighted_row: None,
        }
    }
}

impl JsonModelRust {
    pub fn set_rows_inner(&mut self, nodes: Vec<JsonNode>) {
        self.rows.clear();
        self.rows.reserve(nodes.len());

        for node in nodes {
            self.rows.push(ModelRow {
                display_label: "node".to_string(),
                raw_slice_text: String::new(),
                depth: node.depth as i32,
                has_children: node.node_type != NodeType::Value,
                expanded: false,
                search_hit: false,
                node,
            });
        }
    }
}
