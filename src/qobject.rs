#[path = "gui_handler/recent.rs"]
mod recent;

use crate::{
    gui_handler::gui_handler::{GuiHandlerRust, ModelRow, ViewMode},
    json_viewer_engine::navigation::tree::lines::Tok,
};
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QByteArray, QString, QVariant};
use std::{path::PathBuf, pin::Pin};

use self::qobject::{QHash_i32_QByteArray, QModelIndex};

#[cxx_qt::bridge]
mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("setClipboard.hpp");
        fn set_clipboard_text(text: &QString);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type GuiHandler = super::GuiHandlerRust;

        #[cxx_override]
        #[rust_name = "row_count"]
        fn rowCount(&self, parent: &QModelIndex) -> i32;
        #[cxx_override]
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

        #[qsignal]
        #[cxx_name = "viewportChanged"]
        fn viewport_changed(
            self: Pin<&mut Self>,
            top: f64,
            total: f64,
            selected: i32,
            path: QString,
            status: QString,
            search_label: QString,
            filename: QString,
            message: QString,
            column: QString,
            busy: bool,
        );
        #[qsignal]
        #[cxx_name = "errorLoaded"]
        fn error_loaded(self: Pin<&mut Self>, error: QString);

        #[qinvokable]
        fn load_file(self: Pin<&mut GuiHandler>, path: QString) -> bool;
        #[qinvokable]
        fn close_file(self: Pin<&mut GuiHandler>);
        #[qinvokable]
        fn poll(self: Pin<&mut GuiHandler>);
        #[qinvokable]
        fn set_viewport(self: Pin<&mut GuiHandler>, rows: i32, columns: i32);
        #[qinvokable]
        fn scroll_rows(self: Pin<&mut GuiHandler>, delta: i32);
        #[qinvokable]
        fn scroll_fraction(self: Pin<&mut GuiHandler>, fraction: f64);
        #[qinvokable]
        fn jump_to_row(self: Pin<&mut GuiHandler>, row: QString);
        #[qinvokable]
        fn select_local(self: Pin<&mut GuiHandler>, index: i32);
        #[qinvokable]
        fn select_step(self: Pin<&mut GuiHandler>, delta: i32);
        #[qinvokable]
        fn select_boundary(self: Pin<&mut GuiHandler>, last: bool);
        #[qinvokable]
        fn expand_local(self: Pin<&mut GuiHandler>, index: i32, expand: bool);
        #[qinvokable]
        fn expand_selected(self: Pin<&mut GuiHandler>, expand: bool);
        #[qinvokable]
        fn collapse_all(self: Pin<&mut GuiHandler>);
        #[qinvokable]
        fn switch_view(self: Pin<&mut GuiHandler>, mode: i32);
        #[qinvokable]
        fn pan_text(self: Pin<&mut GuiHandler>, direction: i32);
        #[qinvokable]
        fn reset_column(self: Pin<&mut GuiHandler>);
        #[qinvokable]
        fn toggle_case_insensitive(self: Pin<&mut GuiHandler>, insensitive: bool);
        #[qinvokable]
        fn set_dark(self: Pin<&mut GuiHandler>, dark: bool);
        #[qinvokable]
        fn search_keyword(self: Pin<&mut GuiHandler>, search_keyword: &QString);
        #[qinvokable]
        fn next_hit(self: Pin<&mut GuiHandler>, direction: i32);
        #[qinvokable]
        fn copy_selected(self: Pin<&mut GuiHandler>, what: QString);
        #[qinvokable]
        fn recent_files(&self) -> QString;
        #[qinvokable]
        fn clear_recent(self: Pin<&mut GuiHandler>);
    }
}

const ROLES: [(i32, &str); 7] = [
    (257, "displayLabel"),
    (258, "hasChildren"),
    (259, "expanded"),
    (260, "depth"),
    (261, "searchHit"),
    (262, "highlightedLabel"),
    (263, "rowNumber"),
];

impl qobject::GuiHandler {
    fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().refresh_rows();
        self.as_mut().end_reset_model();
        self.publish();
    }

    fn publish(mut self: Pin<&mut Self>) {
        let binding = self.as_ref();
        let state = binding.rust();
        let top = state.top as f64;
        let total = state.count() as f64;
        let selected = state.selected_local();
        let path = QString::from(state.path());
        let status = QString::from(state.status());
        let search_label = QString::from(state.search_label());
        let filename = QString::from(state.filename());
        let message = QString::from(state.message.as_str());
        let column = QString::from(format!("Byte col {}", state.text_column() + 1));
        let busy = state.busy();
        self.as_mut().viewport_changed(
            top,
            total,
            selected,
            path,
            status,
            search_label,
            filename,
            message,
            column,
            busy,
        );
    }

    fn load_file(mut self: Pin<&mut Self>, path: QString) -> bool {
        let text = path.to_string();
        let local = if text.starts_with("file:") {
            match url::Url::parse(&text)
                .ok()
                .and_then(|u| u.to_file_path().ok())
            {
                Some(path) => path,
                None => {
                    self.as_mut()
                        .error_loaded(QString::from("Invalid local file URL"));
                    return false;
                }
            }
        } else {
            PathBuf::from(text)
        };
        let result = self.as_mut().rust_mut().open(&local);
        match result {
            Ok(()) => {
                let mut files = recent::load();
                let absolute = std::path::absolute(&local).unwrap_or(local);
                recent::remember(&mut files, absolute);
                if let Err(error) = recent::save(&files) {
                    self.as_mut().rust_mut().message =
                        format!("Unable to save recent files: {error}");
                }
                self.refresh();
                true
            }
            Err(error) => {
                self.error_loaded(QString::from(error));
                false
            }
        }
    }

    fn close_file(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().clear_document();
        self.refresh();
    }

    fn poll(mut self: Pin<&mut Self>) {
        if self.as_mut().rust_mut().pump() {
            self.refresh();
        }
    }

    fn set_viewport(mut self: Pin<&mut Self>, rows: i32, columns: i32) {
        self.as_mut()
            .rust_mut()
            .set_viewport(rows.max(1) as usize, columns.max(1) as u64);
        self.refresh();
    }

    fn scroll_rows(mut self: Pin<&mut Self>, delta: i32) {
        self.as_mut().rust_mut().scroll(delta.into());
        self.refresh();
    }

    fn scroll_fraction(mut self: Pin<&mut Self>, fraction: f64) {
        if !fraction.is_finite() {
            return;
        }
        let top = (self.max_top() as f64 * fraction.clamp(0., 1.)).round() as u64;
        self.as_mut().rust_mut().set_top(top);
        self.refresh();
    }

    fn jump_to_row(mut self: Pin<&mut Self>, row: QString) {
        match row.to_string().trim().parse::<u64>() {
            Ok(row) if row > 0 && row <= self.count() => {
                self.as_mut().rust_mut().select(row - 1);
                self.refresh();
            }
            _ => {
                let count = self.count();
                self.as_mut().rust_mut().message = format!("Enter a row between 1 and {count}");
                self.publish();
            }
        }
    }

    fn select_local(mut self: Pin<&mut Self>, index: i32) {
        self.as_mut().rust_mut().select_local(index);
        self.publish();
    }

    fn select_step(mut self: Pin<&mut Self>, delta: i32) {
        self.as_mut().rust_mut().step(delta.into());
        self.refresh();
    }

    fn select_boundary(mut self: Pin<&mut Self>, last: bool) {
        let row = if last {
            self.count().saturating_sub(1)
        } else {
            0
        };
        self.as_mut().rust_mut().select(row);
        self.refresh();
    }

    fn expand_local(mut self: Pin<&mut Self>, index: i32, expand: bool) {
        self.as_mut().rust_mut().expand_local(index, expand);
        self.refresh();
    }

    fn expand_selected(mut self: Pin<&mut Self>, expand: bool) {
        self.as_mut().rust_mut().expand_selected(expand);
        self.refresh();
    }

    fn collapse_all(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().collapse_all();
        self.refresh();
    }

    fn switch_view(mut self: Pin<&mut Self>, mode: i32) {
        self.as_mut()
            .rust_mut()
            .switch_view(ViewMode::from_index(mode));
        self.refresh();
    }

    fn pan_text(mut self: Pin<&mut Self>, direction: i32) {
        self.as_mut().rust_mut().pan(direction.signum().into());
        self.refresh();
    }

    fn reset_column(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().reset_column();
        self.refresh();
    }

    fn recent_files(&self) -> QString {
        QString::from(serde_json::to_string(&recent::load()).unwrap_or_else(|_| "[]".into()))
    }

    fn clear_recent(mut self: Pin<&mut Self>) {
        if let Err(error) = recent::save(&[]) {
            self.as_mut().rust_mut().message = format!("Unable to clear recent files: {error}");
            self.publish();
        }
    }

    fn toggle_case_insensitive(mut self: Pin<&mut Self>, insensitive: bool) {
        self.as_mut().rust_mut().insensitive = insensitive;
    }

    fn set_dark(mut self: Pin<&mut Self>, dark: bool) {
        self.as_mut().rust_mut().dark = dark;
        self.refresh();
    }

    fn search_keyword(mut self: Pin<&mut Self>, search_keyword: &QString) {
        self.as_mut()
            .rust_mut()
            .begin_search(&search_keyword.to_string());
        self.refresh();
    }

    fn next_hit(mut self: Pin<&mut Self>, direction: i32) {
        self.as_mut().rust_mut().next_hit(direction.into());
        self.refresh();
    }

    fn copy_selected(mut self: Pin<&mut Self>, what: QString) {
        let what = what.to_string();
        let value = self.as_mut().rust_mut().copy(&what);
        if let Some(text) = value {
            qobject::set_clipboard_text(&QString::from(text));
            self.as_mut().rust_mut().message = format!("Copied {what}");
        } else {
            self.as_mut().rust_mut().message = "Select a complete row (copy limit: 16 MiB)".into();
        }
        self.publish();
    }

    fn row_count(&self, parent: &QModelIndex) -> i32 {
        if parent.is_valid() {
            0
        } else {
            self.rows.len() as i32
        }
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        if !index.is_valid() {
            return QVariant::default();
        }
        let Some(row) = self.rows.get(index.row() as usize) else {
            return QVariant::default();
        };
        match role {
            257 => QVariant::from(&QString::from(row.label.as_str())),
            258 => QVariant::from(&row.expandable),
            259 => QVariant::from(&row.expanded),
            260 => QVariant::from(&(row.depth as i32)),
            261 => QVariant::from(&row.search_hit),
            262 => QVariant::from(&QString::from(coloured_label(row, self.dark))),
            263 => QVariant::from(&QString::from(row.number.as_str())),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash_i32_QByteArray {
        let mut roles = QHash_i32_QByteArray::default();
        for (role, name) in ROLES {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }
}

// All file text is escaped; a JSON string is never interpreted as markup.
fn coloured_label(row: &ModelRow, dark: bool) -> String {
    let mut html = String::new();
    for (kind, text) in &row.spans {
        let colour = match (kind, dark) {
            (Tok::Key, true) => "#84B9FF",
            (Tok::Key, false) => "#1758AC",
            (Tok::Str, true) => "#A8D99A",
            (Tok::Str, false) => "#247A38",
            (Tok::Num, true) => "#FFC27A",
            (Tok::Num, false) => "#A55012",
            (Tok::Lit, true) => "#D6A9FF",
            (Tok::Lit, false) => "#7940AC",
            (Tok::Invalid, true) => "#FF8C8C",
            (Tok::Invalid, false) => "#B52632",
            (Tok::More, true) => "#9aa6b8",
            (Tok::More, false) => "#748096",
            (Tok::Punct, true) => "#e6eaf2",
            (Tok::Punct, false) => "#202938",
        };
        html.push_str(&format!("<span style=\"color:{colour}\">"));
        for c in text.chars() {
            match c {
                '&' => html.push_str("&amp;"),
                '<' => html.push_str("&lt;"),
                '>' => html.push_str("&gt;"),
                '"' => html.push_str("&quot;"),
                '\'' => html.push_str("&#39;"),
                ' ' => html.push_str("&nbsp;"),
                '\t' => html.push_str("&nbsp;&nbsp;&nbsp;&nbsp;"),
                _ => html.push(c),
            }
        }
        html.push_str("</span>");
    }
    html
}
