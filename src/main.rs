mod json_viewer_engine;
mod types;

mod cxx_bridge;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

use json_viewer_engine::JsonViewerEngine;

// fn main() -> Result<(), String> {
//     let mut engine = JsonViewerEngine::new();
//
//     engine.load_file("test.json")?;
//
//     let res: Result<Vec<types::types::JsonNode>, String> = engine.discover_roots();
//
//     let nodes = res?;
//
//     println!(
//         "File loaded successfully! Size: {} bytes",
//         engine.file_size()
//     );
//
//     println!("Discovered {} root node(s)", nodes.len());
//
//     let keyword = "Shirt";
//
//     let found_nodes = engine.search_keyword(keyword, false);
//
//     println!("found keywords for {:?} root node(s)", found_nodes.len());
//
//     Ok(())
// }
fn main() {
    // 1. Initialize the native GUI Toolkit application instance
    let mut app = QGuiApplication::new();

    // 2. Spin up the QML Engine
    let mut engine = QQmlApplicationEngine::new();

    // 3. Load your layout interface file
    engine.as_mut().unwrap().load(&QUrl::from("src/main.qml"));

    // 4. Fire up the native application execution event loop
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
