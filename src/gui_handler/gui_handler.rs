use url::Url;

use crate::{json_viewer_engine::JsonViewerEngine, types::types::JsonNode};

pub struct GuiHandlerRust {
    engine: JsonViewerEngine,
    pub nodes: Vec<JsonNode>,
}

impl Default for GuiHandlerRust {
    fn default() -> Self {
        Self {
            engine: JsonViewerEngine::new(),
            nodes: vec![],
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

        self.nodes = nodes;

        println!(
            "File loaded successfully! Size: {} bytes",
            self.engine.file_size()
        );

        println!("@@@@@ i am finished calling load_file");
        Ok(())
    }
}
