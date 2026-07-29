use std::fs::File;

use memmap2::Mmap;

pub struct JsonViewerEngine {
    file_path: Option<String>,
    mmap: Option<Mmap>,
}

impl JsonViewerEngine {
    pub fn new() -> Self {
        Self {
            file_path: None,
            mmap: None,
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn load_valid_file() {
        let mut engine = JsonViewerEngine::new();

        let result = engine.load_file("src/json_viewer_engine/testdata/array.json");

        // assert!(result;
        // assert_eq!(result.unwrap_err(), "JsonEngine: File is empty");

        assert!(engine.data().is_some());

        assert!(engine.file_size() == 42);

        // assert_eq!(engine.data().unwrap(), br#"{"name":"Alice"}"#);
        // assert_eq!(engine.file_size(), br#"{"name":"Alice"}"#.len() as u64);

        // Ok(());
    }

    // #[test]
    // fn load_empty_file_fails() {
    //     let mut path = std::env::temp_dir();
    //     path.push("jsonviewer_empty.json");
    //
    //     File::create(&path).unwrap();
    //
    //     let mut engine = JsonViewerEngine::new();
    //
    //     let result = engine.load_file(path.to_str().unwrap());
    //
    //     assert!(result.is_err());
    //     assert_eq!(result.unwrap_err(), "JsonEngine: File is empty");
    //
    //     remove_file(path).unwrap();
    // }
    //
    // #[test]
    // fn close_file_clears_state() {
    //     let mut engine = JsonViewerEngine::new();
    //
    //     engine.close_file();
    //
    //     assert!(engine.data().is_none());
    //     assert_eq!(engine.file_size(), 0);
    // }
}
