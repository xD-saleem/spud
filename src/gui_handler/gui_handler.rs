use crate::json_viewer_engine::JsonViewerEngine;

pub struct GuiHandlerRust {
    engine: JsonViewerEngine,
}

impl Default for GuiHandlerRust {
    fn default() -> Self {
        Self {
            engine: JsonViewerEngine::new(),
        }
    }
}

impl GuiHandlerRust {
    pub fn load_file(&mut self, file_url: String) {
        match self.engine.load_file(&file_url) {
            Ok(_) => {
                let nodes = self
                    .engine
                    .discover_roots()
                    .expect("Failed to discover roots");

                println!(
                    "File loaded successfully! Size: {} bytes",
                    self.engine.file_size()
                );

                println!("Discovered {} root node(s)", nodes.len());
            }
            Err(err) => {
                eprintln!("Failed to load file: {err}");
            }
        }
    }
}
