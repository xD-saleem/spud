use std::{
    fs::File,
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    vec,
};

use aho_corasick::AhoCorasick;
use bstr::ByteSlice;
use memmap2::Mmap;

use crate::types::types::{self, JsonNode, NodeType};

#[derive(Default)]
pub struct JsonViewerEngine {
    file_path: Option<String>,
    mmap: Option<Arc<Mmap>>,
    file_size: usize,
    pub is_jsonl: bool,
}

impl JsonViewerEngine {
    pub fn new() -> Self {
        Self {
            file_path: None,
            mmap: None,
            file_size: 0,
            is_jsonl: false,
        }
    }

    // Closes any currently mapped file and resets engine state.
    pub fn close_file(&mut self) {
        self.file_path = None;
        // Dropping the Mmap instance automatically unmaps the memory (munmap).
        self.mmap = None;
        self.is_jsonl = false;
    }

    pub fn expand_node(&self, node: &types::JsonNode) -> Result<Vec<types::JsonNode>, String> {
        if node.node_type == types::NodeType::Value {
            return Ok(vec![]);
        }

        self.discover_children(node.start, node.end, node.depth + 1, &node.json_path)
    }

    pub fn load_file(&mut self, file_path: &str) -> Result<(), String> {
        println!("Opening: {file_path}");

        self.close_file();

        let file = File::open(file_path)
            .map_err(|e| format!("JsonEngine: failed to open '{file_path}': {e}"))?;

        let metadata = file
            .metadata()
            .map_err(|e| format!("JsonEngine: fstat failed: {e}"))?;

        self.is_jsonl = std::path::Path::new(file_path)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("jsonl") || ext.eq_ignore_ascii_case("ndjson")
            });

        if metadata.len() == 0 {
            return Err("JsonEngine: File is empty".to_string());
        }

        let mmap =
            unsafe { Mmap::map(&file).map_err(|e| format!("JsonEngine: mmap failed: {e}"))? };

        self.file_size = mmap.len();

        self.mmap = Some(Arc::new(mmap));
        self.file_path = Some(file_path.to_string());

        Ok(())
    }
    pub fn key(&self, node: &types::JsonNode) -> &str {
        let mmap = match self.mmap.as_deref() {
            Some(bytes) => bytes,
            None => return "",
        };

        let start = node.key_start;
        let end = node.key_end;

        if end < start || end >= mmap.len() {
            return "";
        }

        std::str::from_utf8(&mmap[start..=end]).unwrap_or("")
    }

    pub fn value(&self, node: &types::JsonNode) -> &str {
        let mmap = match self.mmap.as_deref() {
            Some(bytes) => bytes,
            None => return "",
        };

        let start = node.start;
        let end = node.end;

        if end < start || end >= mmap.len() {
            return "";
        }

        std::str::from_utf8(&mmap[start..=end]).unwrap_or("")
    }

    pub fn file_size(&self) -> usize {
        self.file_size
    }

    pub fn discover_roots(&self) -> Result<Vec<types::JsonNode>, String> {
        let Some(data) = self.mmap.as_deref() else {
            return Ok(Vec::new());
        };

        if data.is_empty() {
            return Ok(Vec::new());
        }

        if self.is_jsonl {
            return self.discover_jsonl_roots(data);
        }

        //This is root of the json path;
        let root = "$";

        self.discover_children(0, data.len() - 1, 0, root)
    }

    fn discover_jsonl_roots(&self, data: &[u8]) -> Result<Vec<types::JsonNode>, String> {
        let mut nodes = Vec::new();

        let mut start = 0;
        let mut index = 0;

        while start < data.len() {
            let mut end = start;

            while end < data.len() && data[end] != b'\n' {
                end += 1;
            }

            let mut line_start = start;
            let mut line_end = end;

            // Trim whitespace.
            while line_start < line_end && is_json_whitespace(data[line_start]) {
                line_start += 1;
            }

            while line_end > line_start && is_json_whitespace(data[line_end - 1]) {
                line_end -= 1;
            }

            if line_start < line_end {
                let node_type = match data[line_start] {
                    b'{' => types::NodeType::Object,
                    b'[' => types::NodeType::Array,
                    _ => types::NodeType::Value,
                };

                nodes.push(types::JsonNode {
                    start: line_start,
                    end: line_end - 1,
                    key_start: 0,
                    key_end: 0,
                    depth: 0,
                    array_index: index,
                    json_path: format!("$[{index}]"),
                    node_type,
                });

                index += 1;
            }

            start = end + 1;
        }

        Ok(nodes)
    }

    fn discover_children(
        &self,
        begin: usize,
        end: usize,
        child_depth: u16,
        parent_path: &str,
    ) -> Result<Vec<types::JsonNode>, String> {
        let Some(data) = self.mmap.as_deref() else {
            return Ok(Vec::new());
        };

        if begin >= end {
            return Ok(Vec::new());
        }

        if end >= data.len() {
            return Err(format!(
                "JSON range {begin}..={end} exceeds mapped length {}",
                data.len()
            ));
        }

        match unsafe { *data.get_unchecked(begin) } {
            b'{' => Ok(discover_object_children(
                data,
                begin,
                end,
                child_depth,
                parent_path,
            )),

            b'[' => Ok(discover_array_children(
                data,
                begin,
                end,
                child_depth,
                parent_path,
            )),

            _ => Ok(Vec::new()),
        }
    }

    // pub fn export_to_file(
    //     &self,
    //     input: &[types::SearchHit],
    //     file_type: &types::FileType,
    // ) -> Result<(), Box<dyn Error>> {
    //     match file_type {
    //         types::FileType::CSV => {
    //             let mut wtr = Writer::from_path("foo.csv")?;
    //
    //             for _hit in input {
    //                 // self.value(node)
    //                 // wtr.serialize(hit)?;
    //             }
    //
    //             wtr.flush()?;
    //         }
    //         types::FileType::JSON => {}
    //         types::FileType::JSONL => {}
    //     }
    //
    //     Ok(())
    // }

    pub fn search_keyword(
        &self,
        keyword: String,
        case_insensitive: bool,
    ) -> Receiver<types::SearchMessage> {
        let (tx, rx) = mpsc::channel();

        let mmap = match &self.mmap {
            Some(mmap) => Arc::clone(mmap),
            None => return rx,
        };

        if keyword.is_empty() {
            return rx;
        }

        //TODO: fix me, should we check keyword is int or string or anything else?
        let keyword = keyword.to_owned();

        std::thread::spawn(move || {
            if case_insensitive {
                let patterns = &[keyword];

                let ac = AhoCorasick::builder()
                    .ascii_case_insensitive(true)
                    .build(patterns)
                    .unwrap();

                for mat in ac.find_iter(mmap.as_ref()) {
                    let start = mat.start();
                    let end = mat.end();

                    let node_result = node_around_offset(start, &mmap);
                    match node_result {
                        Ok(node) => {
                            if tx
                                .send(types::SearchMessage::Hit(types::SearchHit {
                                    node,
                                    match_start: start,
                                    match_end: end,
                                }))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(_err) => {
                            eprintln!("Error resolving node at offset {}: {}", start, _err);
                        }
                    }
                }
            } else {
                // Simple byte exact matching for case sensitive queries
                for index in mmap.find_iter(&keyword) {
                    let start = index;
                    let end = index + keyword.len();

                    let node_result = node_around_offset(start, &mmap);
                    match node_result {
                        Ok(node) => {
                            if tx
                                .send(types::SearchMessage::Hit(types::SearchHit {
                                    node,
                                    match_start: start,
                                    match_end: end,
                                }))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(_err) => {
                            eprintln!("Error resolving node at offset {}: {}", start, _err);
                        }
                    }
                }
            }
        });

        rx
    }
}

#[inline(always)]
fn key_from_data(data: &[u8], key_start: usize, key_end: usize) -> &str {
    if key_start > key_end || key_end >= data.len() {
        return "";
    }

    std::str::from_utf8(&data[key_start..=key_end]).unwrap_or("")
}

#[inline(always)]
fn skip_string(data: &[u8], mut i: usize, end: usize) -> usize {
    i += 1;

    while i <= end {
        let c = unsafe { *data.get_unchecked(i) };

        if c == b'"' {
            return i;
        }

        if c == b'\\' {
            i += 2;
            continue;
        }

        i += 1;
    }

    end
}

#[inline(always)]
fn discover_object_children(
    data: &[u8],
    begin: usize,
    end: usize,
    child_depth: u16,
    json_path: &str,
) -> Vec<types::JsonNode> {
    let mut nodes = Vec::with_capacity(64);

    let ptr = data.as_ptr();

    let mut depth: u8 = 0;

    let mut key_start = 0usize;
    let mut key_end = 0usize;

    let mut value_start = 0usize;
    let mut have_value = false;

    let mut i = begin;

    while i <= end {
        let c = unsafe { *ptr.add(i) };

        match c {
            b'"' => {
                let string_end = skip_string(data, i, end);

                if depth == 1 && !have_value {
                    key_start = i + 1;
                    key_end = string_end - 1;
                }

                i = string_end;
            }

            b':' => {
                if depth != 1 {
                    i += 1;
                    continue;
                }
                let mut j = i + 1;

                while j <= end {
                    let x = unsafe { *ptr.add(j) };

                    if !is_json_whitespace(x) {
                        break;
                    }

                    j += 1;
                }

                value_start = j;
                have_value = true;

                i = j;
                continue;
            }

            b'{' | b'[' => {
                if depth == 1 && !have_value {
                    value_start = i;
                    have_value = true;
                }

                depth += 1;
            }

            b'}' | b']' => {
                if depth == 2 && have_value {
                    let key = key_from_data(data, key_start, key_end);
                    let child_path = json_path_property(json_path, key);

                    push_complex_node(
                        &mut nodes,
                        data,
                        value_start,
                        i,
                        key_start,
                        key_end,
                        child_depth,
                        &child_path,
                    );
                    have_value = false;
                    key_start = 0;
                    key_end = 0;
                }

                depth -= 1;

                if depth == 0 && have_value {
                    let key = key_from_data(data, key_start, key_end);
                    let json_path = json_path_property(json_path, key);

                    push_value_node(
                        &mut nodes,
                        data,
                        value_start,
                        i - 1,
                        key_start,
                        key_end,
                        child_depth,
                        &json_path,
                    );

                    have_value = false;
                }
            }

            b',' => {
                if depth == 1 && have_value {
                    let key = key_from_data(data, key_start, key_end);
                    let child_path = json_path_property(json_path, key);

                    push_value_node(
                        &mut nodes,
                        data,
                        value_start,
                        i - 1,
                        key_start,
                        key_end,
                        child_depth,
                        &child_path,
                    );

                    have_value = false;
                    key_start = 0;
                    key_end = 0;
                }
            }

            _ => {
                if depth == 1 && !have_value && !is_json_whitespace(c) {
                    value_start = i;
                    have_value = true;
                }
            }
        }

        i += 1;
    }

    nodes
}

#[inline(always)]
fn discover_array_children(
    data: &[u8],
    begin: usize,
    end: usize,
    child_depth: u16,
    parent_path: &str,
) -> Vec<types::JsonNode> {
    let mut nodes = Vec::with_capacity(64);

    let ptr = data.as_ptr();

    let mut depth: u8 = 0;

    let mut value_start = 0usize;
    let mut have_value = false;

    let mut array_index: i32 = 0;

    let mut i = begin;

    while i <= end {
        let c = unsafe { *ptr.add(i) };

        match c {
            b'"' => {
                let string_end = skip_string(data, i, end);

                if depth == 1 && !have_value {
                    value_start = i;
                    have_value = true;
                }

                i = string_end;
            }

            b'{' | b'[' => {
                if depth == 1 && !have_value {
                    value_start = i;
                    have_value = true;
                }

                depth += 1;
            }

            b'}' | b']' => {
                if depth == 2 && have_value {
                    let child_path = json_path_index(parent_path, array_index);

                    push_array_complex_node(
                        &mut nodes,
                        data,
                        value_start,
                        i,
                        child_depth,
                        array_index,
                        &child_path,
                    );

                    array_index += 1;
                    have_value = false;
                }

                depth -= 1;

                if depth == 0 && have_value {
                    let child_path = format!("{}[{}]", parent_path, array_index);

                    push_array_value_node(
                        &mut nodes,
                        data,
                        value_start,
                        i - 1,
                        child_depth,
                        array_index,
                        &child_path,
                    );

                    array_index += 1;
                    have_value = false;
                }
            }

            b',' => {
                if depth == 1 && have_value {
                    let child_path = format!("{}[{}]", parent_path, array_index);

                    push_array_value_node(
                        &mut nodes,
                        data,
                        value_start,
                        i - 1,
                        child_depth,
                        array_index,
                        &child_path,
                    );

                    array_index += 1;
                    have_value = false;
                }
            }

            _ => {
                if depth == 1 && !have_value && !is_json_whitespace(c) {
                    value_start = i;
                    have_value = true;
                }
            }
        }

        i += 1;
    }

    nodes
}

//TODO: find a way to optimize this. this is currently allocates a new String
//TODO: create a string at the start and just append the new paths so there'll be one allocated
fn json_path_property(parent: &str, key: &str) -> String {
    let simple = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');

    if simple {
        format!("{parent}.{key}")
    } else {
        let escaped = key.replace('\\', "\\\\").replace('\'', "\\'");
        format!("{parent}['{escaped}']")
    }
}

#[inline(always)]
fn json_path_index(parent: &str, index: i32) -> String {
    format!("{parent}[{index}]")
}

#[inline(always)]
fn push_complex_node(
    nodes: &mut Vec<types::JsonNode>,
    data: &[u8],
    start: usize,
    end: usize,
    key_start: usize,
    key_end: usize,
    depth: u16,
    json_path: &str,
) {
    nodes.push(types::JsonNode {
        start,
        end,

        key_start,
        key_end,

        depth,

        array_index: -1,

        json_path: json_path.to_string(),

        node_type: if unsafe { *data.get_unchecked(start) } == b'{' {
            types::NodeType::Object
        } else {
            types::NodeType::Array
        },
    });
}

#[inline(always)]
fn push_value_node(
    nodes: &mut Vec<types::JsonNode>,
    data: &[u8],
    start: usize,
    mut end: usize,
    key_start: usize,
    key_end: usize,
    depth: u16,
    json_path: &str,
) {
    while end > start && is_json_whitespace(unsafe { *data.get_unchecked(end) }) {
        end -= 1;
    }

    nodes.push(types::JsonNode {
        start,
        end,
        key_start,
        key_end,
        depth,
        array_index: -1,
        json_path: json_path.to_string(),
        node_type: types::NodeType::Value,
    });
}

#[inline(always)]
fn push_array_complex_node(
    nodes: &mut Vec<types::JsonNode>,
    data: &[u8],
    start: usize,
    end: usize,
    depth: u16,
    index: i32,
    json_path: &str,
) {
    nodes.push(types::JsonNode {
        start,
        end,

        key_start: 0,
        key_end: 0,

        depth,

        array_index: index,

        json_path: json_path.to_string(),

        node_type: if unsafe { *data.get_unchecked(start) } == b'{' {
            types::NodeType::Object
        } else {
            types::NodeType::Array
        },
    });
}

#[inline(always)]
fn push_array_value_node(
    nodes: &mut Vec<types::JsonNode>,
    data: &[u8],
    start: usize,
    mut end: usize,
    depth: u16,
    index: i32,
    json_path: &str,
) {
    while end > start && is_json_whitespace(unsafe { *data.get_unchecked(end) }) {
        end -= 1;
    }

    nodes.push(types::JsonNode {
        start,
        end,

        key_start: 0,
        key_end: 0,

        depth,

        array_index: index,
        json_path: json_path.to_string(),

        node_type: types::NodeType::Value,
    });
}

fn node_around_offset(offset: usize, m_data: &Mmap) -> Result<JsonNode, &'static str> {
    let m_file_size = m_data.len();
    if offset >= m_file_size {
        return Err("Provided offset is completely out of bounds of the file");
    }

    // --- Backward Scan ---
    let mut start = offset;
    while start > 0 && m_data[start] != b',' && m_data[start] != b'{' && m_data[start] != b'[' {
        start -= 1;
    }

    if m_data[start] == b',' || m_data[start] == b'{' || m_data[start] == b'[' {
        start += 1;
    }

    // Skip leading whitespaces
    while start < m_file_size && (m_data[start] as char).is_ascii_whitespace() {
        start += 1;
    }

    // --- Forward Scan ---
    let mut end = offset;
    while end < m_file_size && m_data[end] != b',' && m_data[end] != b'}' && m_data[end] != b']' {
        end += 1;
    }

    if end > start {
        end -= 1;
    }

    // Trim trailing whitespaces
    while end > start && (m_data[end] as char).is_ascii_whitespace() {
        end -= 1;
    }

    // --- Type Evaluation ---
    let node_type = if start < m_file_size && m_data[start] == b'{' {
        NodeType::Object
    } else if start < m_file_size && m_data[start] == b'[' {
        NodeType::Array
    } else {
        NodeType::Value
    };

    Ok(JsonNode {
        start,
        end,
        key_start: 0,
        key_end: 0,
        depth: 0,
        array_index: -1,
        node_type,
        json_path: "".to_string(),
    })
}

#[inline(always)]
fn is_json_whitespace(c: u8) -> bool {
    c == b' ' || c == b'\n' || c == b'\r' || c == b'\t'
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{assert_eq, path::PathBuf};

    fn test_file(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("json_viewer_engine")
            .join("testdata")
            .join(name)
    }

    fn receive_found_keywords(rx: Receiver<types::SearchMessage>) -> Vec<types::SearchMessage> {
        let mut found_keywords = Vec::new();
        while let Ok(hit) = rx.recv() {
            found_keywords.push(hit);
        }
        found_keywords
    }

    // #[test]
    // fn export_to_csv() {
    //     let mut engine = JsonViewerEngine::new();
    //
    //     let result = engine.load_file(test_file("veryNested.json").to_str().unwrap());
    //     assert!(result.is_ok(), "load_file failed: {:?}", result.err());
    //
    //     let roots = engine.discover_roots().unwrap();
    //     assert_eq!(roots.len(), 1);
    //
    //     let search_results = engine.search_keyword("Earth", true);
    //
    //     let result = engine.export_to_file(&search_results, &types::FileType::CSV);
    //     assert_eq!(result.is_err(), false);
    // }

    #[test]
    fn parse_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("array.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 3);

        let rx = engine.search_keyword("1".to_string(), true);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);

        let rx = engine.search_keyword("2".to_string(), true);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);

        let rx = engine.search_keyword("3".to_string(), true);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);

        let rx = engine.search_keyword("id".to_string(), true);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 3);

        let rx = engine.search_keyword("id".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 3);
    }

    #[test]
    fn parse_deep_nest() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("deepNest.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 2);

        let rx = engine.search_keyword("alice".to_string(), true);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);

        let rx = engine.search_keyword("bob".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 0);
    }

    #[test]
    fn parse_empty_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("emptyArray.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 0);

        let rx = engine.search_keyword("alice".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 0);
    }

    #[test]
    fn parse_empty_obj() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("emptyObj.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 0);

        let rx = engine.search_keyword("alice".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 0);
    }

    #[test]
    fn parse_escape_quotes() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("escapedQuotes.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 2);

        let rx = engine.search_keyword("escaped ".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);
    }

    #[test]
    fn parse_large_mixed_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("largeMixedArray.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 6);

        let rx = engine.search_keyword("null".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);
    }

    #[test]
    fn parse_nested() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("nested.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 2);

        let rx = engine.search_keyword("London".to_string(), true);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);
    }

    #[test]
    fn test_search_keyword_case_insensitivity() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("mixedCase.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        // 1. Case-insensitive search (ignore_case = true)
        let rx1 = engine.search_keyword("keyword".to_string(), true);
        let rx2 = engine.search_keyword("KEYWORD".to_string(), true);

        let results_insensitive_lower = receive_found_keywords(rx1);
        let results_insensitive_upper = receive_found_keywords(rx2);

        assert!(
            !results_insensitive_lower.is_empty(),
            "Should find matches when searching case-insensitively"
        );
        assert_eq!(
            results_insensitive_lower.len(),
            results_insensitive_upper.len(),
            "Case-insensitive search should return identical result counts for uppercase and lowercase queries"
        );

        // 2. Case-sensitive search (ignore_case = false)
        let rx3 = engine.search_keyword("keyword".to_string(), false);
        let rx4 = engine.search_keyword("KEYWORD".to_string(), false);

        let results_exact_lower = receive_found_keywords(rx3);
        let results_exact_upper = receive_found_keywords(rx4);

        assert!(
            results_insensitive_lower.len() > results_exact_lower.len(),
            "Case-insensitive search should yield more total matches than exact lowercase search"
        );
        assert!(
            results_insensitive_upper.len() > results_exact_upper.len(),
            "Case-insensitive search should yield more total matches than exact uppercase search"
        );

        // 3. Mixed-case value search
        let rx = engine.search_keyword("john.doe".to_string(), true);

        let results_email = receive_found_keywords(rx);
        assert!(
            !results_email.is_empty(),
            "Case-insensitive search should match mixed-case values like 'John.Doe@Example.COM'"
        );
    }

    #[test]
    fn parse_obj() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("obj.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 3);
    }

    #[test]
    fn parse_strings_with_comma() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("stringsWithComma.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 3);
    }

    #[test]
    fn parse_very_nested() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("veryNested.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 1);
    }
    #[test]
    fn parse_very_nested_full() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("veryNested.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        // ===========================================================================
        // Root: universe
        // ===========================================================================

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 1);

        let universe_node = &roots[0];

        let universe_key = engine.key(universe_node);
        assert_eq!(universe_node.json_path, "$.universe");

        assert_eq!(universe_key, "universe");

        let universe_fields = engine.expand_node(universe_node).unwrap();

        assert_eq!(universe_fields.len(), 2);

        // ===========================================================================
        // Universe: galaxies
        // ===========================================================================

        let galaxies_node = &universe_fields[0];

        assert_eq!(galaxies_node.node_type, types::NodeType::Array);
        assert_eq!(galaxies_node.json_path, "$.universe.galaxies");

        assert_eq!(engine.key(galaxies_node), "galaxies");

        let galaxies = engine.expand_node(galaxies_node).unwrap();
        assert_eq!(galaxies.len(), 1);

        // ===========================================================================
        // Galaxies[0]: Milky Way
        // ===========================================================================

        let milky_way_node = &galaxies[0];

        assert_eq!(milky_way_node.node_type, types::NodeType::Object);

        assert_eq!(milky_way_node.json_path, "$.universe.galaxies[0]");
        assert_eq!(milky_way_node.array_index, 0);

        let milky_way_fields = engine.expand_node(milky_way_node).unwrap();
        assert_eq!(milky_way_fields.len(), 2);

        assert_eq!(milky_way_fields[0].json_path, "$.universe.galaxies[0].name");
        assert_eq!(
            milky_way_fields[1].json_path,
            "$.universe.galaxies[0].systems"
        );

        // ---------------------------------------------------------------------------
        // Milky Way: name
        // ---------------------------------------------------------------------------

        let galaxy_name_node = &milky_way_fields[0];

        assert_eq!(galaxy_name_node.node_type, types::NodeType::Value);
        assert_eq!(galaxy_name_node.json_path, "$.universe.galaxies[0].name");

        assert_eq!(engine.key(galaxy_name_node), "name");
        assert_eq!(engine.value(galaxy_name_node), "\"Milky Way\"");

        // ---------------------------------------------------------------------------
        // Milky Way: systems
        // ---------------------------------------------------------------------------

        let systems_node = &milky_way_fields[1];

        assert_eq!(systems_node.node_type, types::NodeType::Array);
        assert_eq!(systems_node.json_path, "$.universe.galaxies[0].systems");

        assert_eq!(engine.key(systems_node), "systems");

        let systems = engine.expand_node(systems_node).unwrap();
        assert_eq!(systems.len(), 1);

        // ===========================================================================
        // Systems[0]: Solar System
        // ===========================================================================

        let solar_system_node = &systems[0];

        assert_eq!(solar_system_node.node_type, types::NodeType::Object);
        assert_eq!(
            solar_system_node.json_path,
            "$.universe.galaxies[0].systems[0]"
        );
        assert_eq!(solar_system_node.array_index, 0);

        let solar_system_fields = engine.expand_node(solar_system_node).unwrap();

        assert_eq!(solar_system_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Solar System: name
        // ---------------------------------------------------------------------------

        let system_name_node = &solar_system_fields[0];

        assert_eq!(
            system_name_node.json_path,
            "$.universe.galaxies[0].systems[0].name"
        );

        assert_eq!(engine.key(system_name_node), "name");
        assert_eq!(engine.value(system_name_node), "\"Solar System\"");

        // ---------------------------------------------------------------------------
        // Solar System: star
        // ---------------------------------------------------------------------------

        let star_node = &solar_system_fields[1];

        assert_eq!(star_node.node_type, types::NodeType::Object);
        assert_eq!(
            star_node.json_path,
            "$.universe.galaxies[0].systems[0].star"
        );
        assert_eq!(engine.key(star_node), "star");

        let star_fields = engine.expand_node(star_node).unwrap();
        assert_eq!(star_fields.len(), 2);

        // ===========================================================================
        // Star: Sun
        // ===========================================================================

        // ---------------------------------------------------------------------------
        // Sun: name
        // ---------------------------------------------------------------------------

        let star_name_node = &star_fields[0];

        assert_eq!(star_name_node.node_type, types::NodeType::Value);
        assert_eq!(
            star_name_node.json_path,
            "$.universe.galaxies[0].systems[0].star.name"
        );

        assert_eq!(engine.key(star_name_node), "name");
        assert_eq!(engine.value(star_name_node), "\"Sun\"");

        // ---------------------------------------------------------------------------
        // Sun: planets
        // ---------------------------------------------------------------------------

        let planets_node = &star_fields[1];

        assert_eq!(planets_node.node_type, types::NodeType::Array);
        assert_eq!(
            planets_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets"
        );

        assert_eq!(engine.key(planets_node), "planets");

        let planets = engine.expand_node(planets_node).unwrap();
        assert_eq!(planets.len(), 1);

        // ===========================================================================
        // Planets[0]: Earth
        // ===========================================================================

        let earth_node = &planets[0];

        assert_eq!(earth_node.node_type, types::NodeType::Object);
        assert_eq!(
            earth_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0]"
        );
        assert_eq!(earth_node.array_index, 0);

        let earth_fields = engine.expand_node(earth_node).unwrap();
        assert_eq!(earth_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Earth: name
        // ---------------------------------------------------------------------------

        let planet_name_node = &earth_fields[0];

        assert_eq!(planet_name_node.node_type, types::NodeType::Value);
        assert_eq!(
            planet_name_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].name",
        );

        assert_eq!(engine.key(planet_name_node), "name");
        assert_eq!(engine.value(planet_name_node), "\"Earth\"");

        // ---------------------------------------------------------------------------
        // Earth: continents
        // ---------------------------------------------------------------------------

        let continents_node = &earth_fields[1];

        assert_eq!(continents_node.node_type, types::NodeType::Array);
        assert_eq!(
            continents_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents"
        );

        assert_eq!(engine.key(continents_node), "continents");

        let continents = engine.expand_node(continents_node).unwrap();
        assert_eq!(continents.len(), 1);

        // ===========================================================================
        // Continents[0]: Europe
        // ===========================================================================

        let europe_node = &continents[0];

        assert_eq!(europe_node.node_type, types::NodeType::Object);
        assert_eq!(
            europe_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0]"
        );

        assert_eq!(europe_node.array_index, 0);

        let europe_fields = engine.expand_node(europe_node).unwrap();
        assert_eq!(europe_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Europe: name
        // ---------------------------------------------------------------------------

        let continent_name_node = &europe_fields[0];

        assert_eq!(continent_name_node.node_type, types::NodeType::Value);
        assert_eq!(
            continent_name_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].name",
        );

        assert_eq!(engine.key(continent_name_node), "name");
        assert_eq!(engine.value(continent_name_node), "\"Europe\"");

        // ---------------------------------------------------------------------------
        // Europe: countries
        // ---------------------------------------------------------------------------

        let countries_node = &europe_fields[1];

        assert_eq!(countries_node.node_type, types::NodeType::Array);
        assert_eq!(
            countries_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries",
        );

        assert_eq!(engine.key(countries_node), "countries");

        let countries = engine.expand_node(countries_node).unwrap();
        assert_eq!(countries.len(), 1);

        // ===========================================================================
        // Countries[0]: UK
        // ===========================================================================

        let uk_node = &countries[0];

        assert_eq!(uk_node.node_type, types::NodeType::Object);
        assert_eq!(
            uk_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0]"
        );

        assert_eq!(uk_node.array_index, 0);

        let uk_fields = engine.expand_node(uk_node).unwrap();
        assert_eq!(uk_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // UK: name
        // ---------------------------------------------------------------------------

        let country_name_node = &uk_fields[0];

        assert_eq!(country_name_node.node_type, types::NodeType::Value);

        assert_eq!(
            country_name_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].name"
        );

        assert_eq!(engine.key(country_name_node), "name");
        assert_eq!(engine.value(country_name_node), "\"UK\"");

        // ---------------------------------------------------------------------------
        // UK: cities
        // ---------------------------------------------------------------------------

        let cities_node = &uk_fields[1];

        assert_eq!(cities_node.node_type, types::NodeType::Array);
        assert_eq!(
            cities_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities"
        );

        assert_eq!(engine.key(cities_node), "cities");

        let cities = engine.expand_node(cities_node).unwrap();
        assert_eq!(cities.len(), 1);

        // ===========================================================================
        // Cities[0]: London
        // ===========================================================================

        let london_node = &cities[0];

        assert_eq!(london_node.node_type, types::NodeType::Object);
        assert_eq!(
            london_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0]"
        );

        assert_eq!(london_node.array_index, 0);

        let london_fields = engine.expand_node(london_node).unwrap();
        assert_eq!(london_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // London: name
        // ---------------------------------------------------------------------------

        let city_name_node = &london_fields[0];

        assert_eq!(city_name_node.node_type, types::NodeType::Value);
        assert_eq!(
            city_name_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].name"
        );

        assert_eq!(engine.key(city_name_node), "name");
        assert_eq!(engine.value(city_name_node), "\"London\"");

        // ---------------------------------------------------------------------------
        // London: details
        // ---------------------------------------------------------------------------

        let details_node = &london_fields[1];

        assert_eq!(details_node.node_type, types::NodeType::Object);
        assert_eq!(
            details_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details"
        );

        assert_eq!(engine.key(details_node), "details");

        let detail_fields = engine.expand_node(details_node).unwrap();
        assert_eq!(detail_fields.len(), 3);

        // ===========================================================================
        // London details
        // ===========================================================================

        // ---------------------------------------------------------------------------
        // population
        // ---------------------------------------------------------------------------

        let population_node = &detail_fields[0];

        assert_eq!(population_node.node_type, types::NodeType::Value);
        assert_eq!(
            population_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.population"
        );

        assert_eq!(engine.key(population_node), "population");
        assert_eq!(engine.value(population_node), "9000000");

        // ---------------------------------------------------------------------------
        // coordinates
        // ---------------------------------------------------------------------------

        let coordinates_node = &detail_fields[1];

        assert_eq!(coordinates_node.node_type, types::NodeType::Object);
        assert_eq!(
            coordinates_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.coordinates"
        );

        assert_eq!(engine.key(coordinates_node), "coordinates");

        let coordinate_fields = engine.expand_node(coordinates_node).unwrap();

        assert_eq!(coordinate_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // latitude
        // ---------------------------------------------------------------------------

        let latitude_node = &coordinate_fields[0];

        assert_eq!(latitude_node.node_type, types::NodeType::Value);
        assert_eq!(
            latitude_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.coordinates.lat"
        );

        assert_eq!(engine.key(latitude_node), "lat");
        assert_eq!(engine.value(latitude_node), "51.5074");

        // ---------------------------------------------------------------------------
        // longitude
        // ---------------------------------------------------------------------------

        let longitude_node = &coordinate_fields[1];

        assert_eq!(longitude_node.node_type, types::NodeType::Value);
        assert_eq!(
            longitude_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.coordinates.lng"
        );

        assert_eq!(engine.key(longitude_node), "lng");
        assert_eq!(engine.value(longitude_node), "-0.1278");

        // ---------------------------------------------------------------------------
        // landmarks
        // ---------------------------------------------------------------------------

        let landmarks_node = &detail_fields[2];

        assert_eq!(landmarks_node.node_type, types::NodeType::Array);
        assert_eq!(
            landmarks_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks"
        );

        assert_eq!(engine.key(landmarks_node), "landmarks");

        let landmarks = engine.expand_node(landmarks_node).unwrap();
        assert_eq!(landmarks.len(), 2);

        // ===========================================================================
        // Landmarks[0]: Big Ben
        // ===========================================================================

        let big_ben_node = &landmarks[0];

        assert_eq!(big_ben_node.node_type, types::NodeType::Object);
        assert_eq!(
            big_ben_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[0]"
        );

        assert_eq!(big_ben_node.array_index, 0);

        let big_ben_fields = engine.expand_node(big_ben_node).unwrap();

        assert_eq!(big_ben_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Big Ben: name
        // ---------------------------------------------------------------------------

        let big_ben_name_node = &big_ben_fields[0];

        assert_eq!(big_ben_name_node.node_type, types::NodeType::Value);
        assert_eq!(
            big_ben_name_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[0].name"
        );

        assert_eq!(engine.key(big_ben_name_node), "name");
        assert_eq!(engine.value(big_ben_name_node), "\"Big Ben\"");

        // ---------------------------------------------------------------------------
        // Big Ben: metadata
        // ---------------------------------------------------------------------------

        let big_ben_metadata_node = &big_ben_fields[1];

        assert_eq!(big_ben_metadata_node.node_type, types::NodeType::Object);
        assert_eq!(
            big_ben_metadata_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[0].metadata"
        );

        assert_eq!(engine.key(big_ben_metadata_node), "metadata");

        let big_ben_metadata_fields = engine.expand_node(big_ben_metadata_node).unwrap();

        assert_eq!(big_ben_metadata_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Big Ben metadata: type
        // ---------------------------------------------------------------------------

        let big_ben_type_node = &big_ben_metadata_fields[0];

        assert_eq!(big_ben_type_node.node_type, types::NodeType::Value);
        assert_eq!(
            big_ben_type_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[0].metadata.type"
        );

        assert_eq!(engine.key(big_ben_type_node), "type");
        assert_eq!(engine.value(big_ben_type_node), "\"clock tower\"");

        // ---------------------------------------------------------------------------
        // Big Ben metadata: visited
        // ---------------------------------------------------------------------------

        let big_ben_visited_node = &big_ben_metadata_fields[1];

        assert_eq!(big_ben_visited_node.node_type, types::NodeType::Value);
        assert_eq!(
            big_ben_visited_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[0].metadata.visited"
        );

        assert_eq!(engine.key(big_ben_visited_node), "visited");
        assert_eq!(engine.value(big_ben_visited_node), "true");

        // ===========================================================================
        // Landmarks[1]: Tower Bridge
        // ===========================================================================

        let tower_bridge_node = &landmarks[1];

        assert_eq!(tower_bridge_node.node_type, types::NodeType::Object);
        assert_eq!(
            tower_bridge_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[1]"
        );

        assert_eq!(tower_bridge_node.array_index, 1);

        let tower_bridge_fields = engine.expand_node(tower_bridge_node).unwrap();

        assert_eq!(tower_bridge_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Tower Bridge: name
        // ---------------------------------------------------------------------------

        let tower_bridge_name_node = &tower_bridge_fields[0];

        assert_eq!(tower_bridge_name_node.node_type, types::NodeType::Value);
        assert_eq!(
            tower_bridge_name_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[1].name"
        );

        assert_eq!(engine.key(tower_bridge_name_node), "name");

        assert_eq!(engine.value(tower_bridge_name_node), "\"Tower Bridge\"");

        // ---------------------------------------------------------------------------
        // Tower Bridge: metadata
        // ---------------------------------------------------------------------------

        let tower_bridge_metadata_node = &tower_bridge_fields[1];

        assert_eq!(
            tower_bridge_metadata_node.node_type,
            types::NodeType::Object
        );

        assert_eq!(engine.key(tower_bridge_metadata_node), "metadata");

        let tower_bridge_metadata_fields = engine.expand_node(tower_bridge_metadata_node).unwrap();

        assert_eq!(tower_bridge_metadata_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Tower Bridge: metadata
        // ---------------------------------------------------------------------------

        let tower_bridge_metadata_node = &tower_bridge_fields[1];

        assert_eq!(
            tower_bridge_metadata_node.node_type,
            types::NodeType::Object
        );

        assert_eq!(
            tower_bridge_metadata_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[1].metadata"
        );

        assert_eq!(engine.key(tower_bridge_metadata_node), "metadata");

        let tower_bridge_metadata_fields = engine.expand_node(tower_bridge_metadata_node).unwrap();

        assert_eq!(tower_bridge_metadata_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Tower Bridge metadata: type
        // ---------------------------------------------------------------------------

        let tower_bridge_type_node = &tower_bridge_metadata_fields[0];

        assert_eq!(tower_bridge_type_node.node_type, types::NodeType::Value);

        assert_eq!(
            tower_bridge_type_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[1].metadata.type"
        );

        assert_eq!(engine.key(tower_bridge_type_node), "type");

        assert_eq!(engine.value(tower_bridge_type_node), "\"bridge\"");

        // ---------------------------------------------------------------------------
        // Tower Bridge metadata: visited
        // ---------------------------------------------------------------------------

        let tower_bridge_visited_node = &tower_bridge_metadata_fields[1];

        assert_eq!(tower_bridge_visited_node.node_type, types::NodeType::Value);

        assert_eq!(
            tower_bridge_visited_node.json_path,
            "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[1].metadata.visited"
        );

        assert_eq!(engine.key(tower_bridge_visited_node), "visited");

        assert_eq!(engine.value(tower_bridge_visited_node), "false");

        // ===========================================================================
        // Universe: metadata
        // ===========================================================================

        let metadata_node = &universe_fields[1];

        assert_eq!(metadata_node.node_type, types::NodeType::Object);

        assert_eq!(metadata_node.json_path, "$.universe.metadata");

        assert_eq!(engine.key(metadata_node), "metadata");

        let metadata_fields = engine.expand_node(metadata_node).unwrap();

        assert_eq!(metadata_fields.len(), 3);

        // ---------------------------------------------------------------------------
        // Metadata: created_at
        // ---------------------------------------------------------------------------

        let created_at_node = &metadata_fields[0];

        assert_eq!(created_at_node.node_type, types::NodeType::Value);

        assert_eq!(created_at_node.json_path, "$.universe.metadata.created_at");

        assert_eq!(engine.key(created_at_node), "created_at");

        assert_eq!(engine.value(created_at_node), "\"2026-04-19T12:00:00Z\"");

        // ---------------------------------------------------------------------------
        // Metadata: version
        // ---------------------------------------------------------------------------

        let version_node = &metadata_fields[1];

        assert_eq!(version_node.node_type, types::NodeType::Value);

        assert_eq!(version_node.json_path, "$.universe.metadata.version");

        assert_eq!(engine.key(version_node), "version");

        assert_eq!(engine.value(version_node), "1");

        // ---------------------------------------------------------------------------
        // Metadata: flags
        // ---------------------------------------------------------------------------

        let flags_node = &metadata_fields[2];

        assert_eq!(flags_node.node_type, types::NodeType::Object);

        assert_eq!(flags_node.json_path, "$.universe.metadata.flags");

        assert_eq!(engine.key(flags_node), "flags");

        let flag_fields = engine.expand_node(flags_node).unwrap();

        assert_eq!(flag_fields.len(), 3);

        // ===========================================================================
        // Flags
        // ===========================================================================

        // ---------------------------------------------------------------------------
        // active
        // ---------------------------------------------------------------------------

        let active_node = &flag_fields[0];

        assert_eq!(active_node.node_type, types::NodeType::Value);

        assert_eq!(active_node.json_path, "$.universe.metadata.flags.active");

        assert_eq!(engine.key(active_node), "active");
        assert_eq!(engine.value(active_node), "true");

        // ---------------------------------------------------------------------------
        // archived
        // ---------------------------------------------------------------------------

        let archived_node = &flag_fields[1];

        assert_eq!(archived_node.node_type, types::NodeType::Value);

        assert_eq!(
            archived_node.json_path,
            "$.universe.metadata.flags.archived"
        );

        assert_eq!(engine.key(archived_node), "archived");

        assert_eq!(engine.value(archived_node), "false");

        // ---------------------------------------------------------------------------
        // experimental
        // ---------------------------------------------------------------------------

        let experimental_node = &flag_fields[2];

        assert_eq!(experimental_node.node_type, types::NodeType::Object);

        assert_eq!(
            experimental_node.json_path,
            "$.universe.metadata.flags.experimental"
        );

        assert_eq!(engine.key(experimental_node), "experimental");

        let experimental_fields = engine.expand_node(experimental_node).unwrap();

        assert_eq!(experimental_fields.len(), 1);

        // ===========================================================================
        // Experimental: featureA
        // ===========================================================================

        let feature_a_node = &experimental_fields[0];

        assert_eq!(feature_a_node.node_type, types::NodeType::Object);

        assert_eq!(
            feature_a_node.json_path,
            "$.universe.metadata.flags.experimental.featureA"
        );

        assert_eq!(engine.key(feature_a_node), "featureA");

        let feature_a_fields = engine.expand_node(feature_a_node).unwrap();

        assert_eq!(feature_a_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // Feature A: enabled
        // ---------------------------------------------------------------------------

        let feature_a_enabled_node = &feature_a_fields[0];

        assert_eq!(feature_a_enabled_node.node_type, types::NodeType::Value);

        assert_eq!(
            feature_a_enabled_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.enabled"
        );

        assert_eq!(engine.key(feature_a_enabled_node), "enabled");

        assert_eq!(engine.value(feature_a_enabled_node), "true");

        // ---------------------------------------------------------------------------
        // Feature A: config
        // ---------------------------------------------------------------------------

        let feature_a_config_node = &feature_a_fields[1];

        assert_eq!(feature_a_config_node.node_type, types::NodeType::Object);

        assert_eq!(
            feature_a_config_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config"
        );

        assert_eq!(engine.key(feature_a_config_node), "config");

        let config_fields = engine.expand_node(feature_a_config_node).unwrap();

        assert_eq!(config_fields.len(), 3);

        // ===========================================================================
        // Feature A config
        // ===========================================================================

        // ---------------------------------------------------------------------------
        // threshold
        // ---------------------------------------------------------------------------

        let threshold_node = &config_fields[0];

        assert_eq!(threshold_node.node_type, types::NodeType::Value);

        assert_eq!(
            threshold_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.threshold"
        );

        assert_eq!(engine.key(threshold_node), "threshold");
        assert_eq!(engine.value(threshold_node), "0.75");

        // ---------------------------------------------------------------------------
        // modes
        // ---------------------------------------------------------------------------

        let modes_node = &config_fields[1];

        assert_eq!(modes_node.node_type, types::NodeType::Array);

        assert_eq!(
            modes_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.modes"
        );

        assert_eq!(engine.key(modes_node), "modes");

        let modes = engine.expand_node(modes_node).unwrap();

        assert_eq!(modes.len(), 2);

        // Modes[0]: auto

        let auto_mode_node = &modes[0];

        assert_eq!(auto_mode_node.node_type, types::NodeType::Value);

        assert_eq!(
            auto_mode_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.modes[0]"
        );

        assert_eq!(auto_mode_node.array_index, 0);

        assert_eq!(engine.value(auto_mode_node), "\"auto\"");

        // Modes[1]: manual

        let manual_mode_node = &modes[1];

        assert_eq!(manual_mode_node.node_type, types::NodeType::Value);

        assert_eq!(
            manual_mode_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.modes[1]"
        );

        assert_eq!(manual_mode_node.array_index, 1);

        assert_eq!(engine.value(manual_mode_node), "\"manual\"");

        // ---------------------------------------------------------------------------
        // history
        // ---------------------------------------------------------------------------

        let history_node = &config_fields[2];

        assert_eq!(history_node.node_type, types::NodeType::Array);

        assert_eq!(
            history_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.history"
        );

        assert_eq!(engine.key(history_node), "history");

        let history_entries = engine.expand_node(history_node).unwrap();

        assert_eq!(history_entries.len(), 2);

        // ===========================================================================
        // History[0]
        // ===========================================================================

        let first_history_node = &history_entries[0];

        assert_eq!(first_history_node.node_type, types::NodeType::Object);

        assert_eq!(
            first_history_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.history[0]"
        );

        assert_eq!(first_history_node.array_index, 0);

        let first_history_fields = engine.expand_node(first_history_node).unwrap();

        assert_eq!(first_history_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // History[0]: timestamp
        // ---------------------------------------------------------------------------

        let first_timestamp_node = &first_history_fields[0];

        assert_eq!(first_timestamp_node.node_type, types::NodeType::Value);

        assert_eq!(
            first_timestamp_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.history[0].timestamp"
        );

        assert_eq!(engine.key(first_timestamp_node), "timestamp");

        assert_eq!(engine.value(first_timestamp_node), "\"2026-01-01\"");

        // ---------------------------------------------------------------------------
        // History[0]: value
        // ---------------------------------------------------------------------------

        let first_history_value_node = &first_history_fields[1];

        assert_eq!(first_history_value_node.node_type, types::NodeType::Value);

        assert_eq!(
            first_history_value_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.history[0].value"
        );

        assert_eq!(engine.key(first_history_value_node), "value");

        assert_eq!(engine.value(first_history_value_node), "0.5");

        // ===========================================================================
        // History[1]
        // ===========================================================================

        let second_history_node = &history_entries[1];

        assert_eq!(second_history_node.node_type, types::NodeType::Object);

        assert_eq!(
            second_history_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.history[1]"
        );

        assert_eq!(second_history_node.array_index, 1);

        let second_history_fields = engine.expand_node(second_history_node).unwrap();

        assert_eq!(second_history_fields.len(), 2);

        // ---------------------------------------------------------------------------
        // History[1]: timestamp
        // ---------------------------------------------------------------------------

        let second_timestamp_node = &second_history_fields[0];

        assert_eq!(second_timestamp_node.node_type, types::NodeType::Value);

        assert_eq!(
            second_timestamp_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.history[1].timestamp"
        );

        assert_eq!(engine.key(second_timestamp_node), "timestamp");

        assert_eq!(engine.value(second_timestamp_node), "\"2026-02-01\"");

        // ---------------------------------------------------------------------------
        // History[1]: value
        // ---------------------------------------------------------------------------

        let second_history_value_node = &second_history_fields[1];

        assert_eq!(second_history_value_node.node_type, types::NodeType::Value);

        assert_eq!(
            second_history_value_node.json_path,
            "$.universe.metadata.flags.experimental.featureA.config.history[1].value"
        );

        assert_eq!(engine.key(second_history_value_node), "value");

        assert_eq!(engine.value(second_history_value_node), "0.65");

        // ===========================================================================
        // Cleanup
        // ===========================================================================
        engine.close_file();
    }

    #[test]
    fn parse_ndjson() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("users.ndjson").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 3);

        // ===========================================================================
        // Line 0: roots[0]
        // ===========================================================================

        let first_line_node = &roots[0];
        assert_eq!(first_line_node.node_type, types::NodeType::Object);
        assert_eq!(first_line_node.array_index, 0);

        let first_line_fields = engine.expand_node(first_line_node).unwrap();
        assert_eq!(first_line_fields.len(), 2);

        let id_node_0 = &first_line_fields[0];
        assert_eq!(id_node_0.node_type, types::NodeType::Value);
        assert_eq!(engine.key(id_node_0), "id");
        assert_eq!(engine.value(id_node_0), "1");

        let user_node_0 = &first_line_fields[1];
        assert_eq!(user_node_0.node_type, types::NodeType::Object);
        assert_eq!(engine.key(user_node_0), "user");

        let user_fields_0 = engine.expand_node(user_node_0).unwrap();
        assert_eq!(user_fields_0.len(), 2);

        let name_node_0 = &user_fields_0[0];
        assert_eq!(name_node_0.node_type, types::NodeType::Value);
        assert_eq!(engine.key(name_node_0), "name");
        assert_eq!(engine.value(name_node_0), "\"Alice\"");

        let city_node_0 = &user_fields_0[1];
        assert_eq!(city_node_0.node_type, types::NodeType::Value);
        assert_eq!(engine.key(city_node_0), "city");
        assert_eq!(engine.value(city_node_0), "\"London\"");

        // ===========================================================================
        // Line 1: roots[1]
        // ===========================================================================

        let second_line_node = &roots[1];
        assert_eq!(second_line_node.node_type, types::NodeType::Object);
        assert_eq!(second_line_node.array_index, 1);

        let second_line_fields = engine.expand_node(second_line_node).unwrap();
        assert_eq!(second_line_fields.len(), 2);

        let id_node_1 = &second_line_fields[0];
        assert_eq!(id_node_1.node_type, types::NodeType::Value);
        assert_eq!(engine.key(id_node_1), "id");
        assert_eq!(engine.value(id_node_1), "2");

        let user_node_1 = &second_line_fields[1];
        assert_eq!(user_node_1.node_type, types::NodeType::Object);
        assert_eq!(engine.key(user_node_1), "user");

        let user_fields_1 = engine.expand_node(user_node_1).unwrap();
        assert_eq!(user_fields_1.len(), 2);

        let name_node_1 = &user_fields_1[0];
        assert_eq!(name_node_1.node_type, types::NodeType::Value);
        assert_eq!(engine.key(name_node_1), "name");
        assert_eq!(engine.value(name_node_1), "\"Bob\"");

        let city_node_1 = &user_fields_1[1];
        assert_eq!(city_node_1.node_type, types::NodeType::Value);
        assert_eq!(engine.key(city_node_1), "city");
        assert_eq!(engine.value(city_node_1), "\"Paris\"");

        // ===========================================================================
        // Line 2: roots[2]
        // ===========================================================================

        let third_line_node = &roots[2];
        assert_eq!(third_line_node.node_type, types::NodeType::Object);
        assert_eq!(third_line_node.array_index, 2);

        let third_line_fields = engine.expand_node(third_line_node).unwrap();
        assert_eq!(third_line_fields.len(), 2);

        let id_node_2 = &third_line_fields[0];
        assert_eq!(id_node_2.node_type, types::NodeType::Value);
        assert_eq!(engine.key(id_node_2), "id");
        assert_eq!(engine.value(id_node_2), "3");

        let user_node_2 = &third_line_fields[1];
        assert_eq!(user_node_2.node_type, types::NodeType::Object);
        assert_eq!(engine.key(user_node_2), "user");

        let user_fields_2 = engine.expand_node(user_node_2).unwrap();
        assert_eq!(user_fields_2.len(), 2);

        let name_node_2 = &user_fields_2[0];
        assert_eq!(name_node_2.node_type, types::NodeType::Value);
        assert_eq!(engine.key(name_node_2), "name");
        assert_eq!(engine.value(name_node_2), "\"Charlie\"");

        let city_node_2 = &user_fields_2[1];
        assert_eq!(city_node_2.node_type, types::NodeType::Value);
        assert_eq!(engine.key(city_node_2), "city");
        assert_eq!(engine.value(city_node_2), "\"Tokyo\"");

        // ===========================================================================
        // Keyword search across lines
        // ===========================================================================

        let rx = engine.search_keyword("id".to_string(), true);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 3);

        let rx = engine.search_keyword("London".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);

        let rx = engine.search_keyword("london".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 0);

        // ===========================================================================
        // Cleanup
        // ===========================================================================
        engine.close_file();
    }

    #[test]
    fn parse_jsonl() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("users.jsonl").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 3);

        // ===========================================================================
        // Line 0: roots[0]
        // ===========================================================================

        let first_line_node = &roots[0];
        assert_eq!(first_line_node.node_type, types::NodeType::Object);
        assert_eq!(first_line_node.array_index, 0);

        let first_line_fields = engine.expand_node(first_line_node).unwrap();
        assert_eq!(first_line_fields.len(), 2);

        let id_node_0 = &first_line_fields[0];
        assert_eq!(id_node_0.node_type, types::NodeType::Value);
        assert_eq!(engine.key(id_node_0), "id");
        assert_eq!(engine.value(id_node_0), "1");

        let user_node_0 = &first_line_fields[1];
        assert_eq!(user_node_0.node_type, types::NodeType::Object);
        assert_eq!(engine.key(user_node_0), "user");

        let user_fields_0 = engine.expand_node(user_node_0).unwrap();
        assert_eq!(user_fields_0.len(), 2);

        let name_node_0 = &user_fields_0[0];
        assert_eq!(name_node_0.node_type, types::NodeType::Value);
        assert_eq!(engine.key(name_node_0), "name");
        assert_eq!(engine.value(name_node_0), "\"Alice\"");

        let city_node_0 = &user_fields_0[1];
        assert_eq!(city_node_0.node_type, types::NodeType::Value);
        assert_eq!(engine.key(city_node_0), "city");
        assert_eq!(engine.value(city_node_0), "\"London\"");

        // ===========================================================================
        // Line 1: roots[1]
        // ===========================================================================

        let second_line_node = &roots[1];
        assert_eq!(second_line_node.node_type, types::NodeType::Object);
        assert_eq!(second_line_node.array_index, 1);

        let second_line_fields = engine.expand_node(second_line_node).unwrap();
        assert_eq!(second_line_fields.len(), 2);

        let id_node_1 = &second_line_fields[0];
        assert_eq!(id_node_1.node_type, types::NodeType::Value);
        assert_eq!(engine.key(id_node_1), "id");
        assert_eq!(engine.value(id_node_1), "2");

        let user_node_1 = &second_line_fields[1];
        assert_eq!(user_node_1.node_type, types::NodeType::Object);
        assert_eq!(engine.key(user_node_1), "user");

        let user_fields_1 = engine.expand_node(user_node_1).unwrap();
        assert_eq!(user_fields_1.len(), 2);

        let name_node_1 = &user_fields_1[0];
        assert_eq!(name_node_1.node_type, types::NodeType::Value);
        assert_eq!(engine.key(name_node_1), "name");
        assert_eq!(engine.value(name_node_1), "\"Bob\"");

        let city_node_1 = &user_fields_1[1];
        assert_eq!(city_node_1.node_type, types::NodeType::Value);
        assert_eq!(engine.key(city_node_1), "city");
        assert_eq!(engine.value(city_node_1), "\"Paris\"");

        // ===========================================================================
        // Line 2: roots[2]
        // ===========================================================================

        let third_line_node = &roots[2];
        assert_eq!(third_line_node.node_type, types::NodeType::Object);
        assert_eq!(third_line_node.array_index, 2);

        let third_line_fields = engine.expand_node(third_line_node).unwrap();
        assert_eq!(third_line_fields.len(), 2);

        let id_node_2 = &third_line_fields[0];
        assert_eq!(id_node_2.node_type, types::NodeType::Value);
        assert_eq!(engine.key(id_node_2), "id");
        assert_eq!(engine.value(id_node_2), "3");

        let user_node_2 = &third_line_fields[1];
        assert_eq!(user_node_2.node_type, types::NodeType::Object);
        assert_eq!(engine.key(user_node_2), "user");

        let user_fields_2 = engine.expand_node(user_node_2).unwrap();
        assert_eq!(user_fields_2.len(), 2);

        let name_node_2 = &user_fields_2[0];
        assert_eq!(name_node_2.node_type, types::NodeType::Value);
        assert_eq!(engine.key(name_node_2), "name");
        assert_eq!(engine.value(name_node_2), "\"Charlie\"");

        let city_node_2 = &user_fields_2[1];
        assert_eq!(city_node_2.node_type, types::NodeType::Value);
        assert_eq!(engine.key(city_node_2), "city");
        assert_eq!(engine.value(city_node_2), "\"Tokyo\"");

        // ===========================================================================
        // Keyword search across lines
        // ===========================================================================

        let rx = engine.search_keyword("id".to_string(), true);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 3);

        let rx = engine.search_keyword("London".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 1);

        let rx = engine.search_keyword("london".to_string(), false);
        let found_keywords = receive_found_keywords(rx);
        assert_eq!(found_keywords.len(), 0);

        // ===========================================================================
        // Cleanup
        // ===========================================================================
        engine.close_file();
    }
}
