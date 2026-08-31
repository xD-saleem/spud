use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use crate::gui_handler::gui_handler::GuiHandlerRust;

use crate::json_model::json_model::JsonModelRust;
use crate::qobject::qobject::{QHash_i32_QByteArray, QModelIndex};
use crate::types::types::JsonNode;

#[cxx_qt::bridge]
mod qobject {

    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;

        type QString = cxx_qt_lib::QString;

        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type JsonModel = super::JsonModelRust;

        #[cxx_override]
        #[rust_name = "row_count"]
        fn rowCount(&self, parent: &QModelIndex) -> i32;

        #[cxx_override]
        #[rust_name = "data"]
        fn data(&self, index: &QModelIndex, role: i32) -> QVariant;

        #[inherit]
        #[rust_name = "begin_insert_rows"]
        fn beginInsertRows(self: Pin<&mut Self>, parent: &QModelIndex, first: i32, last: i32);

        #[inherit]
        #[rust_name = "end_insert_rows"]
        fn endInsertRows(self: Pin<&mut Self>);

        #[cxx_override]
        #[rust_name = "role_names"]
        fn roleNames(&self) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn on_file_loaded(self: Pin<&mut JsonModel>);

    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type GuiHandler = super::GuiHandlerRust;

        #[qinvokable]
        fn load_file(self: Pin<&mut GuiHandler>, path: QString);

        #[qsignal]
        fn file_loaded(self: Pin<&mut GuiHandler>);
    }
}

impl qobject::GuiHandler {
    pub fn load_file(mut self: core::pin::Pin<&mut Self>, path: QString) {
        self.as_mut().rust_mut().load_file(path.to_string());

        println!("I WILL BE CALLING FILE LOADED");
        self.as_mut().file_loaded();
    }
}

impl qobject::JsonModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        println!("row_count() called");
        5
    }

    fn data(&self, index: &QModelIndex, role: i32) -> cxx_qt_lib::QVariant {
        println!("data() row={} role={}", index.row(), role);

        cxx_qt_lib::QVariant::default()
    }

    fn role_names(&self) -> QHash_i32_QByteArray {
        QHash_i32_QByteArray::default()
    }

    fn on_file_loaded(mut self: core::pin::Pin<&mut Self>) {
        println!("JsonModel received file_loaded!");
    }
}
