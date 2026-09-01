use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use crate::gui_handler::gui_handler::GuiHandlerRust;

use crate::qobject::qobject::{QHash_i32_QByteArray, QModelIndex};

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
        type GuiHandler = super::GuiHandlerRust;

        #[qinvokable]
        fn load_file(self: Pin<&mut GuiHandler>, path: QString);

        #[cxx_override]
        #[rust_name = "row_count"]
        fn rowCount(&self, parent: &QModelIndex) -> i32;

        #[cxx_override]
        #[rust_name = "data"]
        fn data(&self, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        #[rust_name = "role_names"]
        fn roleNames(&self) -> QHash_i32_QByteArray;

        #[inherit]
        #[rust_name = "begin_reset_model"]
        fn beginResetModel(self: Pin<&mut Self>);

        #[inherit]
        #[rust_name = "end_reset_model"]
        fn endResetModel(self: Pin<&mut Self>);

    }
}

impl qobject::GuiHandler {
    fn load_file(mut self: core::pin::Pin<&mut Self>, path: QString) {
        let _ = self.as_mut().rust_mut().load_file(path.to_string());

        self.as_mut().begin_reset_model();
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        println!("row_count() called");

        self.rust().nodes.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        if !index.is_valid() || index.row() < 0 {
            return QVariant::default();
        }

        let row_index = index.row() as usize;

        let row = match self.rust().nodes.get(row_index) {
            Some(row) => row,
            None => return cxx_qt_lib::QVariant::default(),
        };

        match role {
            // display_label_role => cxx_qt_lib::QVariant::from(&row.display_label),

            // has_children_role => cxx_qt_lib::QVariant::from(row.has_children),
            // depth_role => cxx_qt_lib::QVariant::from(row.depth),

            // expanded_role => cxx_qt_lib::QVariant::from(row.expanded),

            // search_hit_role => cxx_qt_lib::QVariant::from(row.search_hit),

            // highlighted_label_role => {
            //     // build_highlighted_label(row)
            //     cxx_qt_lib::QVariant::default()
            // }

            // COPY_VALUE_ROLE => QVariant::from(&row.raw_slice_text),

            // COPYABLE_ROLE => QVariant::from(row.node.node_type == NodeType::Value),

            // _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash_i32_QByteArray {
        let mut roles = QHash_i32_QByteArray::default();

        roles.insert(DISPLAY_LABEL_ROLE, QByteArray::from("displayLabel"));

        roles.insert(HAS_CHILDREN_ROLE, QByteArray::from("hasChildren"));

        roles.insert(DEPTH_ROLE, QByteArray::from("depth"));

        roles.insert(EXPANDED_ROLE, QByteArray::from("expanded"));

        roles.insert(SEARCH_HIT_ROLE, QByteArray::from("searchHit"));

        roles.insert(HIGHLIGHTED_LABEL_ROLE, QByteArray::from("highlightedLabel"));

        roles.insert(COPY_VALUE_ROLE, QByteArray::from("copyValue"));

        roles.insert(COPYABLE_ROLE, QByteArray::from("copyable"));

        roles
    }

    // fn clear(mut self: Pin<&mut Self>) {
    //     self.as_mut().begin_reset_model();
    //
    //     self.as_mut().rust_mut().rows.clear();
    //
    //     self.as_mut().end_reset_model();
    // }
}
