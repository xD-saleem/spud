use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("com.spud.json").qml_file("qml/main.qml"))
        .files(["src/qobject.rs"])
        .qt_module("Network")
        // .cc_builder(|cc| {
        //     cc.file("src/clipboard.cpp");
        // })
        .build();
}
