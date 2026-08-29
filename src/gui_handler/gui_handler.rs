use crate::json_viewer_engine::JsonViewerEngine;

#[derive(Default)]
pub struct GuiHandlerRust {
    engine: JsonViewerEngine,
}

impl GuiHandlerRust {
    pub fn new(engine: JsonViewerEngine) -> Self {
        Self { engine }
    }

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
