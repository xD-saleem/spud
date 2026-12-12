use cxx_qt::CxxQtType;

use cxx_qt_lib::CaseSensitivity;
use cxx_qt_lib::QByteArray;
use cxx_qt_lib::QString;
use cxx_qt_lib::QVariant;
use cxx_qt_lib::QVector;

use crate::gui_handler::gui_handler::GuiHandlerRust;

use crate::qobject::qobject::QMap_QString_QVariant;
use crate::qobject::qobject::{QHash_i32_QByteArray, QModelIndex};
use crate::types::types;
use crate::types::types::DEPTH_ROLE;
use crate::types::types::DISPLAY_LABEL_ROLE;
use crate::types::types::EXPANDED_ROLE;
use crate::types::types::HAS_CHILDREN_ROLE;
use crate::types::types::HIGHLIGHTED_LABEL_ROLE;
use crate::types::types::ModelRow;
use crate::types::types::NodeType::Value;
use crate::types::types::SEARCH_HIT_ROLE;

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

        include!("setClipboard.hpp");
        fn set_clipboard_text(text: &QString);

        include!("cxx-qt-lib/qvector.h");
        type QVector_i32 = cxx_qt_lib::QVector<i32>;

        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type GuiHandler = super::GuiHandlerRust;

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(
            self: Pin<&mut Self>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QVector_i32,
        );

        #[qinvokable]
        fn load_file(self: Pin<&mut GuiHandler>, path: QString);

        #[qinvokable]
        fn expand_json_node(self: Pin<&mut GuiHandler>, index: usize);

        #[qinvokable]
        fn toggle_case_insensitive(self: Pin<&mut GuiHandler>, is_insensitive: bool);

        #[qinvokable]
        fn search_keyword(self: Pin<&mut GuiHandler>, search_keyword: &QString);

        #[qinvokable]
        fn next_search_result(self: Pin<&mut GuiHandler>);

        #[qinvokable]
        fn previous_search_result(self: Pin<&mut GuiHandler>);

        #[qinvokable]
        fn collapse_json_node(self: Pin<&mut GuiHandler>, index: i32);

        #[qinvokable]
        fn get_path(self: Pin<&mut GuiHandler>, index: i32) -> QString;

        #[qinvokable]
        fn copy_text_to_clipboard(self: Pin<&mut GuiHandler>, is_value: bool, index: i32);

        #[qinvokable]
        fn copy_path_to_clipboard(self: Pin<&mut GuiHandler>, index: i32);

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

        #[inherit]
        #[rust_name = "begin_insert_rows"]
        fn beginInsertRows(self: Pin<&mut Self>, parent: QModelIndex, first: i32, last: i32);

        #[inherit]
        fn index(self: Pin<&mut Self>, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[rust_name = "end_insert_rows"]
        fn endInsertRows(self: Pin<&mut Self>);

        #[inherit]
        #[rust_name = "begin_remove_rows"]
        fn beginRemoveRows(self: Pin<&mut Self>, parent: QModelIndex, first: i32, last: i32);

        #[inherit]
        #[rust_name = "end_remove_rows"]
        fn endRemoveRows(self: Pin<&mut Self>);

        #[qsignal]
        #[cxx_name = "scrollToRow"]
        fn scroll_to_row(self: Pin<&mut Self>, row: i32);

        #[qsignal]
        #[cxx_name = "searchPositionChanged"]
        fn search_position_changed(self: Pin<&mut Self>, current: i32, total: i32);

        #[qsignal]
        #[cxx_name = "errorLoaded"]
        fn error_loaded(self: Pin<&mut Self>, error: QString);

        #[qsignal]
        #[cxx_name = "fileLoaded"]
        fn file_loaded(self: Pin<&mut Self>, size: usize, duration_loaded_str: QString);

        #[qinvokable]
        fn process_search_results(self: Pin<&mut GuiHandler>) -> QMap_QString_QVariant;

        #[qinvokable]
        fn show_search_results(self: Pin<&mut GuiHandler>);

    }
}

impl qobject::GuiHandler {
    fn load_file(mut self: core::pin::Pin<&mut Self>, path: QString) {
        println!("load_file() {}", path);
        self.as_mut().clear();

        self.as_mut().begin_reset_model();

        let res = self.as_mut().rust_mut().load_file(path.to_string());
        if let Err(err) = res {
            println!("error {}", err);
            self.as_mut().error_loaded(QString::from(&err));
            return;
        }

        let file_size = self.as_mut().rust_mut().get_file_size();

        let duration = self.as_mut().rust_mut().get_file_loaded_duration();

        let duration_loaded_str = match duration {
            Some(d) if d.as_secs() > 0 => {
                format!("{:.2} s", d.as_secs_f64())
            }
            Some(d) => {
                format!("{:.2} ms", d.as_secs_f64() * 1000.0)
            }
            None => "Not loaded".to_string(),
        };

        self.as_mut()
            .file_loaded(file_size, QString::from(&duration_loaded_str));

        println!("load_file() end");
        self.as_mut().end_reset_model();
    }

    fn process_search_results(mut self: core::pin::Pin<&mut Self>) -> QMap_QString_QVariant {
        let (got_result, is_finished) = self.as_mut().rust_mut().process_search_results();
        let mut map = QMap_QString_QVariant::default();

        map.insert("got_result".into(), (&got_result).into());
        map.insert("is_finished".into(), (&is_finished).into());

        map
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let row_idx = index.row();
        if !index.is_valid() || row_idx < 0 || row_idx >= self.rows.len() as i32 {
            return QVariant::default(); // Equivalent to returning {}
        }

        let row = match self.rows.get(row_idx as usize) {
            Some(r) => r,
            None => return QVariant::default(),
        };

        match role {
            DISPLAY_LABEL_ROLE => QVariant::from(&row.display_label),
            HAS_CHILDREN_ROLE => QVariant::from(&row.has_children),
            DEPTH_ROLE => QVariant::from(&row.depth),
            EXPANDED_ROLE => QVariant::from(&row.expanded),
            SEARCH_HIT_ROLE => QVariant::from(&row.search_hit),
            HIGHLIGHTED_LABEL_ROLE => QVariant::from(&self.build_highlighted_label(row)),
            _ => QVariant::default(),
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
        roles
    }

    fn previous_search_result(mut self: core::pin::Pin<&mut Self>) {
        if self.found_keywords.is_empty() {
            return;
        }
        let Some(index) = self.current_search_index else {
            return;
        };

        let current_search_index = index - 1;

        self.as_mut()
            .rust_mut()
            .set_current_search_index(Some(current_search_index));

        self.show_current_search_result();
    }

    fn next_search_result(mut self: core::pin::Pin<&mut Self>) {
        if self.found_keywords.is_empty() {
            return;
        }
        let Some(index) = self.current_search_index else {
            return;
        };

        let current_search_index = (index + 1) % self.found_keywords.len();

        self.as_mut()
            .rust_mut()
            .set_current_search_index(Some(current_search_index));

        self.show_current_search_result();
    }

    fn toggle_case_insensitive(mut self: core::pin::Pin<&mut Self>, is_insensitive: bool) {
        self.as_mut().rust_mut().set_insensitive(is_insensitive);
    }

    fn search_keyword(mut self: core::pin::Pin<&mut Self>, search_keyword: &QString) {
        println!("searching keyword: {}", search_keyword);
        self.as_mut().clear_highlighted_row();

        self.as_mut()
            .rust_mut()
            .search_kewyord_search(search_keyword);

        self.as_mut().rust_mut().search(&search_keyword.to_string());
    }

    fn show_search_results(mut self: core::pin::Pin<&mut Self>) {
        let found_keywords_empty = self.found_keywords.is_empty();
        println!("found keywords {}", found_keywords_empty);

        if found_keywords_empty {
            self.as_mut().search_position_changed(0, 0);
            self.as_mut().scroll_to_row(0);
        }

        self.as_mut().rust_mut().set_current_search_index(Some(0));

        self.show_current_search_result();
    }

    fn show_current_search_result(mut self: core::pin::Pin<&mut Self>) {
        let found_keywords_size = self.found_keywords.len();
        let Some(index) = self.current_search_index else {
            return;
        };

        if index >= found_keywords_size {
            return;
        }

        self.as_mut().clear_highlighted_row();

        let hit = &self.found_keywords[index];

        let hit_begin = hit.match_start;
        let hit_end = hit.match_end;

        self.as_mut()
            .reveal_and_highlight_result(hit_begin, hit_end);

        self.as_mut()
            .search_position_changed(index as i32 + 1, found_keywords_size as i32);
    }

    fn find_smallest_visible_container(
        self: core::pin::Pin<&Self>,
        match_begin: usize,
        match_end: usize,
    ) -> Option<usize> {
        let mut best_row: Option<usize> = None;
        let mut best_range: u64 = u64::MAX;

        for idx in 0..self.rows.len() {
            let candidate = &self.rows[idx];
            let node = &candidate.node;

            if !candidate.has_children {
                continue;
            }

            let contains_match = match_begin >= node.start && match_end <= node.end;

            if !contains_match {
                continue;
            }

            let range = node.end - node.start;

            if (range as u64) < best_range {
                best_range = range as u64;
                best_row = Some(idx);
            }
        }

        best_row
    }

    fn find_visible_match_row(
        self: core::pin::Pin<&mut Self>,
        match_start: usize,
        match_end: usize,
    ) -> Option<usize> {
        let mut best_row: Option<usize> = None;
        let mut best_range: u64 = u64::MAX;

        for idx in 0..self.rows.len() {
            let candidate = &self.rows[idx];
            let node = &candidate.node;

            let contains_match = match_start >= node.start && match_end <= node.end;

            if !contains_match {
                continue;
            }

            if !candidate
                .display_label
                .contains(&self.search_keyword, CaseSensitivity::CaseInsensitive)
            {
                continue;
            }

            let range = node.end - node.start;

            if (range as u64) < best_range {
                best_range = range as u64;
                best_row = Some(idx);
            }
        }

        best_row
    }

    fn reveal_and_highlight_result(
        mut self: core::pin::Pin<&mut Self>,
        match_begin: usize,
        match_end: usize,
    ) {
        const MAXIMUM_EXPANSION_STEPS: usize = 256;

        for _step in 0..MAXIMUM_EXPANSION_STEPS {
            let match_row = self.as_mut().find_visible_match_row(match_begin, match_end);

            if let Some(row) = match_row {
                println!(
                    "Highlighting match row: {} {}",
                    row, self.rows[row].display_label
                );

                self.as_mut().highlight_row(row);
                self.as_mut().scroll_to_row(row as i32);
                return;
            }

            let container_row = match self
                .as_ref()
                .find_smallest_visible_container(match_begin, match_end)
            {
                Some(row) => row,
                None => {
                    println!("No container found for exact match offset");
                    return;
                }
            };

            if self.rows[container_row].expanded {
                println!(
                    "Container already expanded, but leaf not found: {}",
                    self.rows[container_row].display_label
                );

                return;
            }

            self.as_mut().expand_json_node(container_row);
        }
    }

    fn highlight_row(mut self: core::pin::Pin<&mut Self>, row: usize) {
        if row >= self.rows.len() {
            return;
        }

        self.as_mut().rust_mut().mark_as_search_hit(row, true);
        self.as_mut().rust_mut().set_highlighted_row(Some(row));

        let roles = QVector::from([types::SEARCH_HIT_ROLE, types::HIGHLIGHTED_LABEL_ROLE]);

        let model_index = self.as_mut().index(row as i32, 0, &QModelIndex::default());

        self.as_mut()
            .data_changed(&model_index, &model_index, &roles);
    }

    fn clear_highlighted_row(mut self: core::pin::Pin<&mut Self>) {
        let Some(highlighted_row) = self.highlighted_row else {
            return;
        };

        if highlighted_row >= self.rows.len() {
            self.as_mut().rust_mut().set_highlighted_row(None);
            return;
        }

        let roles = QVector::from([types::SEARCH_HIT_ROLE, types::HIGHLIGHTED_LABEL_ROLE]);

        self.as_mut()
            .rust_mut()
            .mark_as_search_hit(highlighted_row, false);

        let model_index = self
            .as_mut()
            .index(highlighted_row as i32, 0, &QModelIndex::default());

        self.as_mut()
            .data_changed(&model_index, &model_index, &roles);

        self.as_mut().rust_mut().set_highlighted_row(None);
    }
    fn copy_path_to_clipboard(self: core::pin::Pin<&mut Self>, target_visual_row: i32) {
        if target_visual_row < 0 {
            return;
        }

        let index = target_visual_row as usize;

        if index >= self.rows.len() {
            return;
        }

        let json_path = &self.rows[target_visual_row as usize].node.json_path;

        let path = QString::from(json_path);

        crate::qobject::qobject::set_clipboard_text(&path);
    }

    fn copy_text_to_clipboard(
        self: core::pin::Pin<&mut Self>,
        is_value_copy: bool,
        target_visual_row: i32,
    ) {
        if target_visual_row < 0 {
            return;
        }

        let index = target_visual_row as usize;

        if index >= self.rows.len() {
            return;
        }

        let node = &self.rows[target_visual_row as usize].node;

        let text = if is_value_copy {
            self.engine.value(node)
        } else {
            self.engine.key(node)
        };

        let qstring = QString::from(text);

        crate::qobject::qobject::set_clipboard_text(&qstring);
    }

    fn get_path(self: core::pin::Pin<&mut Self>, visual_row: i32) -> QString {
        if visual_row < 0 {
            return QString::from("");
        }

        let index = visual_row as usize;

        if index >= self.rows.len() {
            return QString::from("");
        }

        QString::from(&self.rows[index].node.json_path)
    }

    fn collapse_json_node(mut self: core::pin::Pin<&mut Self>, visual_row: i32) {
        if visual_row < 0 {
            return;
        }

        let visual_row = visual_row as usize;

        if visual_row >= self.rows.len() {
            return;
        }

        let parent_depth = self.rows[visual_row].depth;

        let first = visual_row + 1;
        let mut last = first;

        while last < self.rows.len() && self.rows[last].depth > parent_depth {
            last += 1;
        }

        if last > first {
            self.as_mut().begin_remove_rows(
                QModelIndex::default(),
                first as i32,
                (last - 1) as i32,
            );

            self.as_mut().rust_mut().remove_rows(first, last);

            self.as_mut().end_remove_rows();
        }

        self.as_mut().rust_mut().mark_as_expanded(visual_row, false);

        let model_index = self
            .as_mut()
            .index(visual_row as i32, 0, &QModelIndex::default());

        let roles = QVector::from([EXPANDED_ROLE]);

        self.as_mut()
            .data_changed(&model_index, &model_index, &roles);
    }

    fn expand_json_node(mut self: core::pin::Pin<&mut Self>, index: usize) {
        if index >= self.rows.len() {
            return;
        }

        if self.rows[index].expanded {
            return;
        }

        let children = match self.engine.expand_node(&self.rows[index].node) {
            Ok(children) => children,
            Err(err) => {
                eprintln!("Failed to expand node: {}", err);
                return;
            }
        };

        if children.is_empty() {
            return;
        }

        let insert_start = index + 1;
        let insert_end = insert_start + children.len() - 1;

        self.as_mut().begin_insert_rows(
            QModelIndex::default(),
            insert_start as i32,
            insert_end as i32,
        );

        for (offset, child) in children.into_iter().enumerate() {
            let display_label = self.build_label(&child);
            let has_children = child.node_type != Value;
            let depth = child.depth;

            let row = ModelRow {
                node: child,
                display_label,
                has_children,
                expanded: false,
                search_hit: false,
                depth,
            };

            self.as_mut()
                .rust_mut()
                .insert_row(insert_start + offset, row);
        }

        self.as_mut().end_insert_rows();

        self.as_mut().rust_mut().mark_as_expanded(index, true);

        let model_index = self
            .as_mut()
            .index(index as i32, 0, &QModelIndex::default());

        let roles = QVector::from([EXPANDED_ROLE]);

        self.as_mut()
            .data_changed(&model_index, &model_index, &roles);
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rust().rows.len() as i32
    }

    fn build_highlighted_label(&self, row: &ModelRow) -> QString {
        let plain_rust = row.display_label.to_string();

        if !row.search_hit || self.search_keyword.is_empty() {
            return QString::from(html_escape(&plain_rust));
        }

        let keyword_rust = self.search_keyword.to_string();

        if let Some(match_index) = plain_rust.to_lowercase().find(&keyword_rust.to_lowercase()) {
            let before = &plain_rust[..match_index];
            let matched = &plain_rust[match_index..match_index + keyword_rust.len()];
            let after = &plain_rust[match_index + keyword_rust.len()..];
            let highlighted = format!(
                "{}<span style=\"background-color:#ffd740;color:#000000;\">{}</span>{}",
                html_escape(before),
                html_escape(matched),
                html_escape(after)
            );

            QString::from(&highlighted)
        } else {
            println!(
                "Keyword not present in label: {} {}",
                keyword_rust, plain_rust
            );
            QString::from(&html_escape(&plain_rust))
        }
    }

    fn clear(mut self: core::pin::Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().rows.clear();
        self.as_mut().end_reset_model();
    }
}

fn html_escape(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&apos;".to_string(),
            _ => c.to_string(),
        })
        .collect()
}
