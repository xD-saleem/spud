mod fixtures;

use super::*;
use crate::json_viewer_engine::{navigation::tree::lines::Tok, storage::file::Mode};
use std::path::Path;

fn finish(d: &mut JsonViewerEngine) {
    let timeout = Instant::now() + Duration::from_secs(15);
    while d.indexing() {
        assert!(Instant::now() < timeout, "indexing timed out");
        d.pump();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(d.error.is_none(), "{:?}", d.error);
}

#[test]
fn original_spud_root_and_expansion() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nested.json");
    let mut d = JsonViewerEngine::open(&path, Mode::Mmap).unwrap();
    finish(&mut d);
    let rows = d.visible(0, 10);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].depth, 0);
    assert!(rows[0].expandable);
    d.expand(&rows[0].path);
    assert!(d.row_count() > 2);
    d.collapse(&rows[0].path);
    assert_eq!(d.row_count(), 2);
}

#[test]
fn jsonl_virtual_root() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/users.jsonl");
    let mut d = JsonViewerEngine::open(&path, Mode::Mmap).unwrap();
    finish(&mut d);
    assert_eq!(d.row_count(), 3);
    let page = d.visible(1, 1);
    assert_eq!(page[0].path, vec![1]);
    assert_eq!(page[0].depth, 0);
}

#[test]
fn tree_labels_keep_semantic_types_and_utf8_boundaries() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/colouredTree.json");
    let mut d = JsonViewerEngine::open(&path, Mode::Mmap).unwrap();
    finish(&mut d);
    let rows = d.visible(0, 20);
    assert_eq!(rows.len(), 7);
    let expected = [
        ("a:é", "\"hello: world\"", Tok::Str),
        ("number", "-42.5", Tok::Num),
        ("boolean", "true", Tok::Lit),
        ("missing", "null", Tok::Lit),
        ("object", "{…}", Tok::Punct),
        ("array", "[…]", Tok::Punct),
        ("empty", "[…]", Tok::Punct),
    ];
    for (row, (key, value, kind)) in rows.iter().zip(expected) {
        assert_eq!(row.key(), key);
        assert_eq!(row.value(), value);
        assert_eq!(row.value_kind, kind);
        assert_eq!(row.label, format!("{key} : {value}"));
    }
    d.expand(&rows[4].path);
    let expanded = d.visible(0, 20);
    assert!(
        expanded
            .iter()
            .any(|r| r.key() == "x" && r.value_kind == Tok::Num)
    );
}

#[test]
fn formatted_view_syntax_and_offset_navigation() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nested.json");
    let mut d = JsonViewerEngine::open(&path, Mode::Mmap).unwrap();
    finish(&mut d);
    let source = std::fs::read(&path).unwrap();
    let rows = d.pretty_visible(0, 100);
    let formatted = rows
        .iter()
        .map(|r| r.content.text())
        .collect::<Vec<_>>()
        .join("\n");
    let original: serde_json::Value = serde_json::from_slice(&source).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&formatted).unwrap(),
        original
    );
    assert_eq!(d.pretty_count(), rows.len() as u64);
    let offset = source.windows(6).position(|x| x == b"market").unwrap() as u64;
    let line = d.pretty_locate(offset).unwrap();
    let row = d.pretty_visible(line, 1).pop().unwrap();
    assert!(
        row.content
            .spans
            .iter()
            .any(|(t, s)| *t == Tok::Str && s == "\"market\"")
    );
    assert!(
        row.content
            .spans
            .iter()
            .any(|(t, s)| *t == Tok::Key && s == "\"name\"")
    );
    assert!(d.copy_pretty_row(line).unwrap().contains("market"));
}

#[test]
fn raw_text_lines_and_mode_switch() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nested.json");
    let mut d = JsonViewerEngine::open(&path, Mode::Mmap).unwrap();
    d.enable_text();
    finish(&mut d);
    let data = std::fs::read_to_string(path).unwrap();
    let expected: Vec<_> = data.split('\n').collect();
    assert_eq!(d.text_count(), expected.len() as u64);
    let rows = d.text_visible(0, 100, 0, 100);
    assert_eq!(
        rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        expected
    );
    let offset = data.find("market").unwrap() as u64;
    let (row, col) = d.text_locate(offset).unwrap();
    assert_eq!((row, col), (2, 13));
    assert!(d.copy_text_row(row).unwrap().contains("market"));
    d.disable_text();
    assert_eq!(d.row_count(), 2);
    d.enable_text();
    assert_eq!(d.text_locate(offset), Some((row, col)));
}

#[test]
fn raw_text_long_lines_utf8_and_search() {
    let path = std::env::temp_dir().join(format!("spud-text-{}.json", std::process::id()));
    let text = format!("[\"{}needle\"]\n", "é界".repeat(20_000));
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .unwrap();
    use std::io::Write;
    file.write_all(text.as_bytes()).unwrap();
    drop(file);
    {
        let mut d = JsonViewerEngine::open(&path, Mode::Mmap).unwrap();
        d.enable_text();
        finish(&mut d);
        assert!(d.text_count() > 1000);
        let offset = text.find("needle").unwrap() as u64;
        let (r, _) = d.text_locate(offset).unwrap();
        let rows = d.text_visible(r.saturating_sub(1), 3, 0, 1024);
        assert!(
            rows.iter()
                .any(|row| row.start <= offset && offset < row.end)
        );
        for pair in rows.windows(2) {
            if pair[0].line == pair[1].line {
                assert_eq!(pair[0].end, pair[1].start);
            }
        }
        for row in rows {
            assert_eq!(row.text, &text[row.start as usize..row.end as usize]);
        }
        let last = d.text_visible(d.text_count() - 1, 1, 0, 1024);
        assert_eq!(last[0].text, "");
        assert_eq!(last[0].line, 1);
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn raw_jsonl_and_horizontal_panning() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/users.jsonl");
    let mut d = JsonViewerEngine::open(&path, Mode::Mmap).unwrap();
    finish(&mut d);
    let first = d.text_visible(0, 1, 0, 5);
    let shifted = d.text_visible(0, 1, 5, 5);
    assert_eq!(first[0].start, 0);
    assert_eq!(shifted[0].display_start, 5);
    assert_eq!(first[0].line, shifted[0].line);
    assert_eq!(d.text_locate(5), Some((0, 5)));
}

#[test]
fn virtual_rows_large_array() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("spud-virtual-{}.json", std::process::id()));
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .unwrap();
    write!(f, "[").unwrap();
    for i in 0..200_000 {
        if i > 0 {
            write!(f, ",").unwrap();
        }
        write!(f, "{i}").unwrap();
    }
    write!(f, "]").unwrap();
    drop(f);
    {
        let mut d = JsonViewerEngine::open(&path, Mode::Mmap).unwrap();
        finish(&mut d);
        assert_eq!(d.row_count(), 200_000);
        let rows = d.visible(150_000, 3);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].label, "[150000] : 150000");
        assert_eq!(d.expanded.len(), 1);
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn nonexistent_file_returns_a_typed_error() {
    // A fresh directory guarantees that the requested file does not exist.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("spud-open-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let missing = dir.join("missing.json");

    let typed = JsonViewerEngine::open_checked(&missing, Mode::Mmap);
    let legacy = JsonViewerEngine::open(&missing, Mode::Mmap);
    let directory = JsonViewerEngine::open_checked(&dir, Mode::Mmap);

    let empty = dir.join("empty.json");
    std::fs::write(&empty, b"").unwrap();
    let empty_result = JsonViewerEngine::open_checked(&empty, Mode::Mmap);

    std::fs::remove_dir_all(&dir).unwrap();

    assert!(matches!(typed, Err(OpenError::NotFound)));
    assert!(matches!(legacy, Err(message) if message == "The file doesn't exist."));
    assert!(matches!(directory, Err(OpenError::NotRegularFile)));
    assert!(matches!(empty_result, Err(OpenError::EmptyFile)));
}

#[test]
fn only_not_found_io_errors_become_missing_file_errors() {
    use crate::json_viewer_engine::CoreError;
    use std::io::{Error, ErrorKind};

    let missing = CoreError::Io(Error::from(ErrorKind::NotFound));
    assert!(matches!(OpenError::from(missing), OpenError::NotFound));

    let denied = CoreError::Io(Error::from(ErrorKind::PermissionDenied));
    assert!(matches!(
        OpenError::from(denied),
        OpenError::Core(CoreError::Io(error))
            if error.kind() == ErrorKind::PermissionDenied
    ));
}
