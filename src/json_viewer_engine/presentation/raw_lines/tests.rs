use super::*;
use crate::json_viewer_engine::{
    Format, IndexConfig, indexing::catalog::index_slice, storage::file::Mode,
};
use std::io::Write;

#[test]
fn partial_minified_line_is_replaced_when_index_finishes() {
    let path = std::env::temp_dir().join(format!("spud-partial-{}.json", std::process::id()));
    let text = format!("[\"{}\"]\n42\n", "a".repeat(140_000));
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .unwrap();
    file.write_all(text.as_bytes()).unwrap();
    drop(file);
    {
        let source = Source::open(&path, Mode::Mmap).unwrap();
        let cfg = IndexConfig::new(Format::Ndjson);
        let mut partial = index_slice(&text.as_bytes()[..80_000], &cfg).unwrap();
        partial.complete = false;
        partial.long_lines.clear(); // unfinished line not published yet
        let mut layout = TextLayout::new(&source, &partial);
        assert_eq!(layout.count(), 80_000u64.div_ceil(WRAP_BYTES));
        assert_eq!(
            layout.visible(&source, &partial, 1000, 1, 0, 64)[0].start,
            64_000
        );
        let full = index_slice(text.as_bytes(), &cfg).unwrap();
        layout.update(&source, &full);
        let fresh = TextLayout::new(&source, &full);
        assert_eq!(layout.count(), fresh.count());
        let last = layout.visible(&source, &full, layout.count() - 2, 2, 0, 64);
        assert_eq!(last[0].text, "42");
        assert_eq!(last[1].text, "");
    }
    std::fs::remove_file(path).unwrap();
}
