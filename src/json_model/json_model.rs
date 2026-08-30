use std::sync::{Arc, Mutex};

use crate::types::types::{JsonNode, ModelRow};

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
