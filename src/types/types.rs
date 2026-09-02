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
    pub match_start: u32,
    pub match_end: u32,
}

pub struct ModelRow {
    pub display_label: QString,
    pub raw_slice_text: QString,
    pub has_children: bool,
    pub expanded: bool,
    pub search_hit: bool,
    pub depth: i32,
    pub node: JsonNode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonNode {
    //Should we convert to usize?
    pub start: u32, // First byte of the value
    pub end: u32,   // Last byte of the value

    pub key_start: u32, // First character of key
    pub key_end: u32,   // Last character of key

    pub depth: u16,
    pub array_index: i32,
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

pub enum JsonRoles {
    // DisplayLabelRole = Qt::UserRole + 1,
    HasChildrenRole,
    DepthRole,
    ExpandedRole,
    SearchHitRole,
    HighlightedLabelRole,
    CopyValueRole,
    CopyableRole,
}
