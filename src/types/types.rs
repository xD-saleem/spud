use cxx_qt_lib::QString;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Object,
    Array,
    Value,
}

pub enum FileType {
    CSV,
    JSONL,
    JSON,
}

#[derive(Serialize)]
pub struct SearchHit {
    // pub node: JsonNode,
    pub match_start: usize,
    pub match_end: usize,
}

const USER_ROLE: i32 = 256;
pub const DISPLAY_LABEL_ROLE: i32 = USER_ROLE + 1;
pub const HAS_CHILDREN_ROLE: i32 = USER_ROLE + 2;
pub const DEPTH_ROLE: i32 = USER_ROLE + 3;
pub const EXPANDED_ROLE: i32 = USER_ROLE + 4;
pub const SEARCH_HIT_ROLE: i32 = USER_ROLE + 5;
pub const HIGHLIGHTED_LABEL_ROLE: i32 = USER_ROLE + 6;

pub const COPY_VALUE_ROLE: i32 = USER_ROLE + 7;
pub const COPYABLE_ROLE: i32 = USER_ROLE + 8;

pub struct ModelRow {
    pub display_label: QString,
    pub raw_slice_text: QString,
    pub has_children: bool,
    pub expanded: bool,
    pub search_hit: bool,
    pub depth: u16,
    pub node: JsonNode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonNode {
    //Should we convert to usize?
    pub start: usize, // First byte of the value
    pub end: usize,   // Last byte of the value

    pub key_start: usize, // First character of key
    pub key_end: usize,   // Last character of key

    pub depth: u16,
    pub array_index: i32,
    //TODO change to type
    pub node_type: NodeType,

    pub json_path: String,
}

impl Default for JsonNode {
    fn default() -> Self {
        Self {
            json_path: "".to_string(),
            start: 0,
            end: 0,
            key_start: 0,
            key_end: 0,
            depth: 0,
            array_index: -1,
            node_type: NodeType::Value,
        }
    }
}
