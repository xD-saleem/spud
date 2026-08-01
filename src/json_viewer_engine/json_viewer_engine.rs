use std::{fs::File, vec};

use memmap2::Mmap;

use crate::types::types;

pub struct JsonViewerEngine {
    file_path: Option<String>,
    mmap: Option<Mmap>,
    filesize: i64,
}

impl JsonViewerEngine {
    pub fn new() -> Self {
        Self {
            file_path: None,
            mmap: None,
            filesize: 0,
        }
    }

    // Closes any currently mapped file and resets engine state.
    pub fn close_file(&mut self) -> () {
        self.file_path = None;
        // Dropping the Mmap instance automatically unmaps the memory (munmap).
        self.mmap = None;
    }

    pub fn load_file(&mut self, file_path: &str) -> Result<(), String> {
        std::print!("{}", file_path);
        self.close_file();
        let path: &str = file_path.as_ref();

        //TODO avoid unwrap;
        let file = File::open(path).unwrap();

        let metadata = file
            .metadata()
            .map_err(|e| format!("JsonEngine: fstat failed: {e}"))?;
        //
        if metadata.len() == 0 {
            return Err("JsonEngine: File is empty".to_string());
        }

        // Safety: We treat the file as read-only. Modifying the underlying file on disk
        // while mapped can cause undefined behavior in safe Rust.
        let mmap: Mmap =
            unsafe { Mmap::map(&file).map_err(|e| format!("JsonEngine: mmap failed: {e}"))? };

        self.mmap = Some(mmap);
        self.file_path = Some(path.to_string());

        Ok(())
    }

    pub fn data(&self) -> Option<&[u8]> {
        self.mmap.as_ref().map(|m| &m[..])
    }

    pub fn file_size(&self) -> u64 {
        self.mmap.as_ref().map_or(0, |m| m.len() as u64)
    }

    pub fn discover_roots(&self) -> Result<Vec<types::JsonNode>, String> {
        let Some(data) = &self.mmap else {
            return Ok(Vec::new());
        };

        if data.is_empty() {
            return Ok(Vec::new());
        }

        self.discover_children(0, (data.len() - 1) as u32, 0)
    }

    pub fn discover_children(
        &self,
        begin: u32,
        end: u32,
        child_depth: u16,
    ) -> Result<Vec<types::JsonNode>, String> {
        let mut nodes: Vec<types::JsonNode> = Vec::new();

        let Some(data) = self.mmap.as_ref() else {
            return Ok(nodes);
        };

        let begin_usize = begin as usize;
        let end_usize = end as usize;

        if begin >= end {
            return Ok(nodes);
        }

        if begin_usize >= data.len() || end_usize >= data.len() {
            return Err(format!(
                "JSON range {begin}..={end} is outside mmap length {}",
                data.len()
            ));
        }

        let root = data[begin_usize];

        if root != b'{' && root != b'[' {
            return Ok(nodes);
        }

        let parent_is_object = root == b'{';
        let parent_is_array = root == b'[';

        let mut array_index: i32 = 0;
        let mut in_string = false;
        let mut escape = false;

        let mut depth: i32 = 0;

        let mut key_start: u32 = 0;
        let mut key_end: u32 = 0;

        let mut value_start: u32 = 0;
        let mut have_value_start = false;

        for i in begin..=end {
            let c = data[i as usize];

            if in_string {
                if escape {
                    escape = false;
                } else if c == b'\\' {
                    escape = true;
                } else if c == b'"' {
                    in_string = false;

                    if parent_is_object && depth == 1 && key_end == 0 {
                        key_end = i.saturating_sub(1);
                    }
                }

                continue;
            }

            if c == b'"' {
                in_string = true;

                if parent_is_object && depth == 1 && !have_value_start {
                    key_start = i + 1;
                    key_end = 0;
                } else if parent_is_array && depth == 1 && !have_value_start {
                    value_start = i;
                    have_value_start = true;
                }

                continue;
            }

            if c == b':' {
                if parent_is_object && depth == 1 {
                    let mut j = i + 1;

                    while j <= end && is_json_whitespace(data[j as usize]) {
                        j += 1;
                    }

                    if j <= end {
                        value_start = j;
                        have_value_start = true;
                    }
                }

                continue;
            }

            if c == b'{' || c == b'[' {
                if !have_value_start && depth == 1 {
                    value_start = i;
                    have_value_start = true;
                }

                depth += 1;
                continue;
            }

            if c == b'}' || c == b']' {
                // Closing a direct nested object or array.
                if have_value_start
                    && matches!(data[value_start as usize], b'{' | b'[')
                    && depth == 2
                {
                    let node_array_index = if parent_is_array {
                        let current = array_index;
                        array_index += 1;
                        current
                    } else {
                        -1
                    };

                    let node = types::JsonNode {
                        start: value_start,
                        end: i,
                        key_start: if parent_is_object { key_start } else { 0 },
                        key_end: if parent_is_object { key_end } else { 0 },
                        depth: child_depth,
                        array_index: node_array_index,
                        node_type: if data[value_start as usize] == b'{' {
                            types::NodeType::Object
                        } else {
                            types::NodeType::Array
                        },
                    };

                    nodes.push(node);

                    have_value_start = false;
                    key_start = 0;
                    key_end = 0;
                }

                depth -= 1;

                // Final primitive value before the parent's closing bracket.
                if depth == 0
                    && have_value_start
                    && !matches!(data[value_start as usize], b'{' | b'[')
                {
                    let mut value_end = i.saturating_sub(1);

                    while value_end > value_start && is_json_whitespace(data[value_end as usize]) {
                        value_end -= 1;
                    }

                    let node_array_index = if parent_is_array {
                        let current = array_index;
                        array_index += 1;
                        current
                    } else {
                        -1
                    };

                    let node = types::JsonNode {
                        start: value_start,
                        end: value_end,
                        key_start: if parent_is_object { key_start } else { 0 },
                        key_end: if parent_is_object { key_end } else { 0 },
                        depth: child_depth,
                        array_index: node_array_index,
                        node_type: types::NodeType::Value,
                    };

                    nodes.push(node);

                    have_value_start = false;
                    key_start = 0;
                    key_end = 0;
                }

                continue;
            }

            // Start of a primitive: number, true, false, or null.
            if depth == 1 && !have_value_start && !is_json_whitespace(c) && c != b',' {
                value_start = i;
                have_value_start = true;
            }

            // Primitive terminated by a comma.
            if c == b',' && depth == 1 && have_value_start {
                let mut value_end = i.saturating_sub(1);

                while value_end > value_start && is_json_whitespace(data[value_end as usize]) {
                    value_end -= 1;
                }

                let node_array_index = if parent_is_array {
                    let current = array_index;
                    array_index += 1;
                    current
                } else {
                    -1
                };

                let node = types::JsonNode {
                    start: value_start,
                    end: value_end,
                    key_start: if parent_is_object { key_start } else { 0 },
                    key_end: if parent_is_object { key_end } else { 0 },
                    depth: child_depth,
                    array_index: node_array_index,
                    node_type: types::NodeType::Value,
                };

                nodes.push(node);

                have_value_start = false;
                key_start = 0;
                key_end = 0;
            }
        }

        Ok(nodes)
    }
}

#[inline]
fn is_json_whitespace(c: u8) -> bool {
    matches!(c, b' ' | b'\n' | b'\r' | b'\t')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/array.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 42);
    }

    #[test]
    fn parse_deep_nest() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/deepNest.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 258);
    }

    #[test]
    fn parse_empty_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/emptyArray.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 3);
    }

    #[test]
    fn parse_empty_obj() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/emptyObj.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 3);
    }

    #[test]
    fn parse_escape_quotes() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/escapedQuotes.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 94);
    }

    #[test]
    fn parse_large_mixed_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/largeMixedArray.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 69);
    }

    #[test]
    fn parse_nested() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/nested.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 144);
    }

    #[test]
    fn parse_obj() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/obj.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 50);
    }

    #[test]
    fn parse_strings_with_comma() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/stringsWithComma.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 102);
    }

    #[test]
    fn parse_very_nested() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/veryNested.json");
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());
        assert!(engine.file_size() == 2429);
    }
}
