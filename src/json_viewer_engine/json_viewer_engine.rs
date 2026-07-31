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

    pub fn discover_roots(&mut self) -> Result<Vec<types::JsonNode>, String> {
        let mmap = match &self.mmap {
            Some(m) => m,
            none => return Ok(vec![]),
        };

        if self.file_size() == 0 {
            return Ok(vec![]);
        }

        Ok(vec![])
    }
    pub fn discover_children(
        &mut self,
        begin: u32,
        end: u32,
        child_depth: u16,
    ) -> Result<Vec<types::JsonNode>, String> {
        let nodes: Vec<types::JsonNode> = vec![];
        if self.mmap.is_none() || begin >= end {
            return Ok(nodes);
        }

        let data = self.mmap.as_ref().unwrap();

        // let root: u8 = data[begin as usize];
        let root: char = data[begin as usize] as char;

        if root != '{' && root != '[' {
            return Ok(nodes);
        }

        let parent_is_object: bool = root == '{';

        let parent_is_array: bool = root == '[';

        let array_index: i32 = 0;
        let in_string: bool = false;
        let escape: bool = false;

        let depth = 0;

        let key_start = 0;
        let key_end = 0;

        let value_start = 0;
        let have_value_start = false;

        for i in begin..end {
            let c = data[i as usize];
            if in_string {
                if escape {
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == '"' {
                    in_string = false;
                    if parent_is_object && depth == 1 && key_end == 0 {
                        key_end = i - 1;
                    }
                }
                continue;
            }

            if c == '"' {
                in_string = true;

                if parent_is_object && depth == 1 && have_value_start {
                    key_start = i + 1;
                    key_end = 0;
                } else if !parent_is_object && depth == 1 && !have_value_start {
                    value_start = i;
                    have_value_start = true;
                }
            }

            if c == "{" || c == '[' {
                if !have_value_start && depth == 1 {
                    value_start = i;
                    have_value_start = true;
                }

                depth += 1;
                continue;
            }

            if c == '}' || c == ']' {
                if have_value_start
                    && (data[value_start as usize] == b'{' || data[value_start as usize] == b'[')
                    && depth == 2
                {
                    let mut node = types::JsonNode {
                        start: value_start,
                        end: i,
                        key_start: if parent_is_object { key_start } else { 0 },
                        key_end: if parent_is_object { key_end } else { 0 },
                        depth: child_depth,
                        array_index: if parent_is_array {
                            array_index += 1
                        } else {
                            -1
                        },
                    };
                    // node.arrayIndex = parentIsArray ? arrayIndex++ : -1;
                    // node.type = (m_data[valueStart] == '{') ? JsonNode::Type::Object
                    //                                         : JsonNode::Type::Array;
                    //
                    // out.push_back(std::move(node));

                    have_value_start = false;
                    key_start = 0;
                    key_end = 0;
                }
            }
        }

        Ok(());
    }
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
