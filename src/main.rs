mod json_viewer_engine;
mod types;

// use json_viewer_engine::JsonViewerEngine;
//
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
//     Ok(())
// }

mod cxx_qt_bridge;

use cxx_qt_lib::QGuiApplication;
use cxx_qt_lib::QQmlApplicationEngine;

fn main() {
    println!("Hello");
    // let mut app = QGuiApplication::new();
    //
    // let mut engine = QQmlApplicationEngine::new();
    //
    // let backend = cxx_qt_bridge::ffi::MyObject::new();
    //
    // engine
    //     .root_context()
    //     .set_context_property("backend", backend);
    //
    // engine.load("qrc:/Main.qml");
    //
    // app.exec();
}
