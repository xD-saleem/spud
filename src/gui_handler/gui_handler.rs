use crate::{json_viewer_engine::JsonViewerEngine, types::types::JsonNode, types::types::ModelRow};

pub struct GuiHandlerRust {
    engine: JsonViewerEngine,
    pub nodes: Vec<JsonNode>,
    pub rows: Vec<ModelRow>,
}

impl Default for GuiHandlerRust {
    fn default() -> Self {
        Self {
            engine: JsonViewerEngine::new(),
            nodes: vec![],
            rows: vec![],
        }
    }
}

impl GuiHandlerRust {
    pub fn load_file(&mut self, file_url: String) -> Result<(), String> {
        self.engine.load_file(&file_url)?;
        let nodes = self
            .engine
            .discover_roots()
            .map_err(|e| format!("Failed to discover roots: {e}"))?;

        println!("Discovered {} root node(s)", nodes.len());

        // self.nodes = nodes;

        for node in nodes {
            let r = ModelRow {
                node: node,
                display_label: todo!(),
                raw_slice_text: todo!(),
                has_children: todo!(),
                expanded: todo!(),
                search_hit: todo!(),
                depth: todo!(),
            };
            self.rows.push(r);
        }

        // for (const auto &node : nodes) {
        //   ModelRow row;
        //
        //   row.node = node;
        //   row.displayLabel = buildLabel(node);
        //   row.rawSliceText = "";
        //   row.depth = node.depth;
        //   row.hasChildren = node.type != JsonNode::Type::Value;
        //   row.expanded = false;
        //
        //   m_rows.push_back(std::move(row));
        // }

        println!(
            "File loaded successfully! Size: {} bytes",
            self.engine.file_size()
        );

        Ok(())
    }
}
