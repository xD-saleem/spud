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
        let url = Url::parse(&file_url).map_err(|e| format!("Invalid file URL: {e}"))?;

        let path = url
            .to_file_path()
            .map_err(|_| "URL is not a valid local file URL".to_string())?;

        let path = path
            .to_str()
            .ok_or_else(|| "File path is not valid UTF-8".to_string())?;

        println!("Opening: {path}");

        self.engine.load_file(path)?;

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

        Ok(())
    }
}
