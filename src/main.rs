mod gui_handler;
mod json_viewer_engine;
mod qobject;
mod types;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
use gui_handler::GuiHandler;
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

// src/main.rs
//

fn main() {
    let mut app = QGuiApplication::new();
    let mut qml_app_engine = QQmlApplicationEngine::new();

    let mut _engine = JsonViewerEngine::new();
    let mut _gui_handler = GuiHandler::new();

    if let Some(qml_app_engine) = qml_app_engine.as_mut() {
        qml_app_engine.load(&QUrl::from("qrc:/qt/qml/com/spud/json/qml/main.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
