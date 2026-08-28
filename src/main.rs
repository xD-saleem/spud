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

// src/main.rs
mod cxx_bridge;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

fn main() {
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    cxx_qt_lib::qml_register_type::<cxx_bridge::qobject::HelloWorld>(
        "com.example.backend",
        1,
        0,
        "HelloWorld",
    );

    // 2. Load your file path
    if let Some(engine_mut) = engine.as_mut() {
        engine_mut.load(&QUrl::from("src/main.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
