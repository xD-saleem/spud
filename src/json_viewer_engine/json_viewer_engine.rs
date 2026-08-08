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
        let Some(data) = self.mmap.as_deref() else {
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

        match unsafe { *data.get_unchecked(begin) } {
            b'{' => Ok(discover_object_children(data, begin, end, child_depth)),

            b'[' => Ok(discover_array_children(data, begin, end, child_depth)),

            _ => Ok(Vec::new()),
        }
    }

    fn key(&self, node: &types::JsonNode) -> &str {
        let Some(data) = self.mmap.as_ref() else {
            return "";
        };

        let start = node.key_start as usize;
        let end = node.key_end as usize;

        if end < start || end >= data.len() {
            return "";
        }

        let bytes = &data[start..=end];

        std::str::from_utf8(bytes).unwrap_or("")
    }

    fn value(&self, node: &types::JsonNode) -> &str {
        let Some(data) = self.mmap.as_ref() else {
            return "";
        };

        let start = node.start as usize;
        let end = node.end as usize;

        if end < start || end >= data.len() {
            return "";
        }

        let bytes = &data[start..=end];

        std::str::from_utf8(bytes).unwrap_or("")
    }
}

#[inline(always)]
fn skip_string(data: &[u8], mut i: usize, end: usize) -> usize {
    i += 1;

    while i <= end {
        let c = unsafe { *data.get_unchecked(i) };

        //TODO: use memchr in the future.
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
                    push_complex_node(
                        &mut nodes,
                        data,
                        value_start,
                        i,
                        key_start,
                        key_end,
                        child_depth,
                    );

                    have_value = false;
                    key_start = 0;
                    key_end = 0;
                }

                depth -= 1;

                if depth == 0 && have_value {
                    push_value_node(
                        &mut nodes,
                        data,
                        value_start,
                        i - 1,
                        key_start,
                        key_end,
                        child_depth,
                    );

                    have_value = false;
                }
            }

            b',' => {
                if depth == 1 && have_value {
                    push_value_node(
                        &mut nodes,
                        data,
                        value_start,
                        i - 1,
                        key_start,
                        key_end,
                        child_depth,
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
                    push_array_complex_node(
                        &mut nodes,
                        data,
                        value_start,
                        i,
                        child_depth,
                        array_index,
                    );

                    array_index += 1;
                    have_value = false;
                }

                depth -= 1;

                if depth == 0 && have_value {
                    push_array_value_node(
                        &mut nodes,
                        data,
                        value_start,
                        i - 1,
                        child_depth,
                        array_index,
                    );

                    array_index += 1;
                    have_value = false;
                }
            }

            b',' => {
                if depth == 1 && have_value {
                    push_array_value_node(
                        &mut nodes,
                        data,
                        value_start,
                        i - 1,
                        child_depth,
                        array_index,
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

#[inline(always)]
fn push_complex_node(
    nodes: &mut Vec<types::JsonNode>,
    data: &[u8],
    start: usize,
    end: usize,
    key_start: usize,
    key_end: usize,
    depth: u16,
) {
    nodes.push(types::JsonNode {
        start: start as u32,
        end: end as u32,

        key_start: key_start as u32,
        key_end: key_end as u32,

        depth,

        array_index: -1,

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
) {
    while end > start && is_json_whitespace(unsafe { *data.get_unchecked(end) }) {
        end -= 1;
    }

    nodes.push(types::JsonNode {
        start: start as u32,
        end: end as u32,
        key_start: key_start as u32,
        key_end: key_end as u32,
        depth,
        array_index: -1,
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
) {
    nodes.push(types::JsonNode {
        start: start as u32,
        end: end as u32,

        key_start: 0,
        key_end: 0,

        depth,

        array_index: index,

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
) {
    while end > start && is_json_whitespace(unsafe { *data.get_unchecked(end) }) {
        end -= 1;
    }

    nodes.push(types::JsonNode {
        start: start as u32,
        end: end as u32,

        key_start: 0,
        key_end: 0,

        depth,

        array_index: index,

        node_type: types::NodeType::Value,
    });
}

#[inline(always)]
fn is_json_whitespace(c: u8) -> bool {
    c == b' ' || c == b'\n' || c == b'\r' || c == b'\t'
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_file(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("json_viewer_engine")
            .join("testdata")
            .join(name)
    }

    #[test]
    fn parse_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("array.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());
        assert!(engine.data().is_some());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 3);

        engine.close_file();
    }

    #[test]
    fn parse_deep_nest() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("deepNest.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());
        assert!(engine.data().is_some());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 2);

        engine.close_file();
    }

    #[test]
    fn parse_empty_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("emptyArray.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());
        assert!(engine.data().is_some());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 0);
    }

    #[test]
    fn parse_empty_obj() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("emptyObj.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());
        assert!(engine.data().is_some());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 0);

        engine.close_file();
    }

    #[test]
    fn parse_escape_quotes() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("escapedQuotes.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        assert!(engine.data().is_some());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 2);

        engine.close_file();
    }

    #[test]
    fn parse_large_mixed_array() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("largeMixedArray.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 6);

        engine.close_file();
    }

    #[test]
    fn parse_nested() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("nested.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 2);

        engine.close_file();
    }

    #[test]
    fn parse_obj() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("obj.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 3);

        engine.close_file();
    }

    #[test]
    fn parse_strings_with_comma() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("stringsWithComma.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 3);

        engine.close_file();
    }

    #[test]
    fn parse_very_nested() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file(test_file("veryNested.json").to_str().unwrap());
        assert!(result.is_ok(), "load_file failed: {:?}", result.err());

        let roots = engine.discover_roots().unwrap();
        assert_eq!(roots.len(), 1);

        engine.close_file();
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

        let universe_key = engine.key(&universe_node);
        assert_eq!(universe_key, "universe");

        let universe_value = engine.value(&universe_node);
        //TODO
        // assert_eq!(universe_value, "universe");

        engine.close_file();
    }
}
