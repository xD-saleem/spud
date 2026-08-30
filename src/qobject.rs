use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use crate::gui_handler::gui_handler::GuiHandlerRust;

use crate::json_model::json_model::JsonModelRust;
use crate::types::types::JsonNode;

#[cxx_qt::bridge]
mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");

        type QString = cxx_qt_lib::QString;

        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type JsonModel = super::JsonModelRust;

        #[qobject]
        #[qml_element]
        type GuiHandler = super::GuiHandlerRust;

        #[qinvokable]
        fn load_file(self: Pin<&mut GuiHandler>, path: QString);

    }
}

impl qobject::GuiHandler {
    pub fn load_file(mut self: core::pin::Pin<&mut Self>, path: QString) {
        self.as_mut().rust_mut().load_file(path.to_string());
    }
}

use std::pin::Pin;

impl qobject::JsonModel {
    pub fn set_rows(mut self: Pin<&mut Self>, nodes: Vec<JsonNode>) {
        unsafe {
            // self.as_mut().begin_reset_model();

            self.as_mut().rust_mut().set_rows_inner(nodes);

            // self.as_mut().end_reset_model();
        }
    }
}
