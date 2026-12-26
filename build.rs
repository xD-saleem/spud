#[cfg(feature = "qt")]
use cxx_qt_build::{CxxQtBuilder, QmlModule};

#[cfg(feature = "qt")]
fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("com.spud.json").qml_file("qml/main.qml"))
        .files(["src/qobject.rs"])
        .qt_module("Network")
        .cpp_files(["src/cpp/setClipboard.cpp", "src/cpp/setClipboard.hpp"])
        .qrc("assets/images.qrc")
        .build();
}

#[cfg(not(feature = "qt"))]
fn main() {}
