mod json_viewer_engine;
mod types;

use json_viewer_engine::JsonViewerEngine;

fn main() -> Result<(), String> {
    let mut engine = JsonViewerEngine::new();

    engine.load_file("test.json")?;

    let res: Result<Vec<types::types::JsonNode>, String> = engine.discover_roots();

    let nodes = res?;

    println!(
        "File loaded successfully! Size: {} bytes",
        engine.file_size()
    );

    println!("Discovered {} root node(s)", nodes.len());

    let keyword = "Shirt";

    //insensitivity (true): Shirt = found keywords for 175192 root node(s) === GOOD
    //sensitivity (false): Shirt = found keywords for 409349 root node(s) === GOOD
    let found_nodes = engine.search_keyword(keyword, false);

    println!("found keywords for {:?} root node(s)", found_nodes.len());

    Ok(())
}
