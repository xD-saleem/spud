use crate::{json_viewer_engine::JsonViewerEngine, types};

pub struct GuiHandler {
    engine: JsonViewerEngine,
}

impl GuiHandler {
    pub fn new(engine: JsonViewerEngine) -> Self {
        Self { engine: engine }
    }

    fn load_file(&mut self, file_url: String) {
        let result = self.engine.load_file(&file_url);

        match result {
            Ok(_res) => {
                let res = self.engine.discover_roots();

                let nodes = res.unwrap();

                println!(
                    "File loaded successfully! Size: {} bytes",
                    self.engine.file_size()
                );

                println!("Discovered {} root node(s)", nodes.len());
            }
            Err(err) => {
                panic!("Failed to load file: {err}");
            }
        }
    }
}
