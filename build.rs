fn main() {
    cxx_qt_build::CxxQtBuilder::new()
        .file("src/cxx_qt_bridge.rs")
        .qrc("qml/qml.qrc")
        .build();
}
