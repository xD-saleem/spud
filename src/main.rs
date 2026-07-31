mod json_viewer_engine;
mod types;

use json_viewer_engine::JsonViewerEngine;

fn main() -> Result<(), String> {
    let mut engine = JsonViewerEngine::new();

    engine.load_file("test.json")?;

    println!(
        "File loaded successfully! Size: {} bytes",
        engine.file_size()
    );
    Ok(())
}
