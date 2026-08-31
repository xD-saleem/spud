mod gui_handler;
mod json_model;
mod json_viewer_engine;
mod qobject;
mod types;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

fn main() {
    let mut app = QGuiApplication::new();
    let mut qml_app_engine = QQmlApplicationEngine::new();

    if let Some(engine) = qml_app_engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/com/spud/json/qml/main.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
