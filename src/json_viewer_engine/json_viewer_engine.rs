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
        let Some(data) = self.mmap.as_deref() else {
            return Ok(Vec::new());
        };

        let begin = begin as usize;
        let end = end as usize;

        if begin >= end {
            return Ok(Vec::new());
        }

        if end >= data.len() {
            return Err(format!(
                "JSON range {begin}..={end} exceeds mapped length {}",
                data.len()
            ));
        }

        match data[begin] {
            b'{' => Ok(discover_children_impl::<true>(
                data,
                begin,
                end,
                child_depth,
            )),
            b'[' => Ok(discover_children_impl::<false>(
                data,
                begin,
                end,
                child_depth,
            )),
            _ => Ok(Vec::new()),
        }
    }
}

#[inline]

fn discover_children_impl<const IS_OBJECT: bool>(
    data: &[u8],
    begin: usize,
    end: usize,
    child_depth: u16,
) -> Vec<types::JsonNode> {
    // A small initial allocation avoids early growth without reserving a
    // massive amount for large files.
    let mut nodes = Vec::with_capacity(256);

    let mut array_index = 0_i32;

    let mut in_string = false;
    let mut escape = false;
    let mut depth = 0_i32;

    let mut key_start = 0_usize;
    let mut key_end = 0_usize;

    let mut value_start = 0_usize;
    let mut have_value_start = false;

    let mut i = begin;

    while i <= end {
        let c = data[i];

        if in_string {
            if escape {
                escape = false;
            } else if c == b'\\' {
                escape = true;
            } else if c == b'"' {
                in_string = false;

                if IS_OBJECT && depth == 1 && key_end == 0 {
                    key_end = i - 1;
                }
            }

            i += 1;
            continue;
        }

        match c {
            b'"' => {
                in_string = true;

                if IS_OBJECT {
                    if depth == 1 && !have_value_start {
                        key_start = i + 1;
                        key_end = 0;
                    }
                } else if depth == 1 && !have_value_start {
                    // String value inside an array includes its quotes.
                    value_start = i;
                    have_value_start = true;
                }

                i += 1;
                continue;
            }

            b':' => {
                if IS_OBJECT && depth == 1 {
                    let mut j = i + 1;

                    while j <= end && is_json_whitespace(data[j]) {
                        j += 1;
                    }

                    if j <= end {
                        value_start = j;
                        have_value_start = true;
                    }
                }

                i += 1;
                continue;
            }

            b'{' | b'[' => {
                if !have_value_start && depth == 1 {
                    value_start = i;
                    have_value_start = true;
                }

                depth += 1;
                i += 1;
                continue;
            }

            b'}' | b']' => {
                /*
                 * Complete a direct nested object or array.
                 */
                if have_value_start && depth == 2 {
                    let first = data[value_start];

                    if first == b'{' || first == b'[' {
                        nodes.push(types::JsonNode {
                            start: value_start as u32,
                            end: i as u32,
                            key_start: if IS_OBJECT { key_start as u32 } else { 0 },
                            key_end: if IS_OBJECT { key_end as u32 } else { 0 },
                            depth: child_depth,
                            array_index: next_array_index::<IS_OBJECT>(&mut array_index),
                            node_type: if first == b'{' {
                                types::NodeType::Object
                            } else {
                                types::NodeType::Array
                            },
                        });

                        have_value_start = false;
                        key_start = 0;
                        key_end = 0;
                    }
                }

                depth -= 1;

                /*
                 * Complete the final primitive or string value before the
                 * parent's closing delimiter.
                 */
                if depth == 0 && have_value_start {
                    let first = data[value_start];

                    if first != b'{' && first != b'[' {
                        let value_end = trim_value_end(data, value_start, i - 1);

                        nodes.push(types::JsonNode {
                            start: value_start as u32,
                            end: value_end as u32,
                            key_start: if IS_OBJECT { key_start as u32 } else { 0 },
                            key_end: if IS_OBJECT { key_end as u32 } else { 0 },
                            depth: child_depth,
                            array_index: next_array_index::<IS_OBJECT>(&mut array_index),
                            node_type: types::NodeType::Value,
                        });

                        have_value_start = false;
                        key_start = 0;
                        key_end = 0;
                    }
                }

                i += 1;
                continue;
            }

            b',' => {
                if depth == 1 && have_value_start {
                    let value_end = trim_value_end(data, value_start, i - 1);

                    nodes.push(types::JsonNode {
                        start: value_start as u32,
                        end: value_end as u32,
                        key_start: if IS_OBJECT { key_start as u32 } else { 0 },
                        key_end: if IS_OBJECT { key_end as u32 } else { 0 },
                        depth: child_depth,
                        array_index: next_array_index::<IS_OBJECT>(&mut array_index),
                        node_type: types::NodeType::Value,
                    });

                    have_value_start = false;
                    key_start = 0;
                    key_end = 0;
                }

                i += 1;
                continue;
            }

            _ => {}
        }

        // Start of number, true, false, or null.
        if depth == 1 && !have_value_start && !is_json_whitespace(c) {
            value_start = i;
            have_value_start = true;
        }

        i += 1;
    }

    nodes
}

#[inline(always)]
fn next_array_index<const IS_OBJECT: bool>(array_index: &mut i32) -> i32 {
    if IS_OBJECT {
        -1
    } else {
        let current = *array_index;
        *array_index += 1;
        current
    }
}

#[inline(always)]
fn trim_value_end(data: &[u8], value_start: usize, mut value_end: usize) -> usize {
    while value_end > value_start && is_json_whitespace(data[value_end]) {
        value_end -= 1;
    }

    value_end
}

#[inline(always)]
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
