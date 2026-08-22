#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Object,
    Array,
    Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonNode {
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
