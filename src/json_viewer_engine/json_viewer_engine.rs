use std::{fs::File, vec};

use memmap2::Mmap;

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

    pub fn discover_roots(&mut self) -> Result<Vec<i32>, String> {
        let mmap = match &self.mmap {
            Some(m) => m,
            None => return Ok(()),
        };

        if self.file_size() == 0 {
            return Ok(());
        }
        Ok(vec![1, 2, 344])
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
