pub mod gui_handler;
pub mod json_viewer_engine;

#[cfg(feature = "qt")]
mod qobject;

#[cfg(feature = "qt")]
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

#[cfg(feature = "qt")]
pub fn run() {
    let mut app = QGuiApplication::new();
    if let Some(mut application) = app.as_mut() {
        application
            .as_mut()
            .set_organization_name(&QString::from("Spud"));
        application
            .as_mut()
            .set_application_name(&QString::from("spud"));
        application
            .as_mut()
            .set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
    }
    let mut qml_app_engine = QQmlApplicationEngine::new();

    if let Some(engine) = qml_app_engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/com/spud/json/qml/main.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
