pub struct JsonModelRust {
    rows: Vec<JsonRow>,
}

pub struct JsonRow {
    pub display_label: String,
    pub highlighted_label: String,
    pub depth: i32,
    pub has_children: bool,
    pub expanded: bool,
    pub search_hit: bool,
}

impl Default for JsonModelRust {
    fn default() -> Self {
        Self { rows: Vec::new() }
    }
}
