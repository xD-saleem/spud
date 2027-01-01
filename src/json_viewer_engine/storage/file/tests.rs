use super::*;
use crate::json_viewer_engine::Format;

#[test]
fn detects_formats() {
    assert_eq!(
        detect_format(b"{\"a\":1}\n{\"a\":2}\n", None),
        Format::Ndjson
    );
    assert_eq!(detect_format(b"{\n  \"a\": 1\n}\n", None), Format::Json);
    assert_eq!(detect_format(b"[1,2]", None), Format::Json);
    assert_eq!(detect_format(b"{\"a\":", Some("JSONL")), Format::Ndjson);
    assert_eq!(detect_format(b"{\"a\":\"cut", None), Format::Json);
}

fn tmp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("json-viewer-engine-src-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn maps_file_and_empty_file() {
    let p = tmp("a.json", b"[1]");
    assert_eq!(
        Source::open(&p, Mode::Mmap).unwrap().mapped_bytes(),
        Some(&b"[1]"[..])
    );
    let e = tmp("e.json", b"");
    assert!(Source::open(&e, Mode::Mmap).unwrap().is_empty());
}

#[test]
fn sniffs_content() {
    assert_eq!(sniff_content(b"{\"a\": 1}\n"), Content::Text);
    assert_eq!(
        sniff_content(&[0xEF, 0xBB, 0xBF, b'{', b'}']),
        Content::Text
    );
    assert_eq!(
        sniff_content(&[0xFF, 0xFE, b'{', 0, b'}', 0]),
        Content::Utf16Le
    );
    let le: Vec<u8> = "{\"név\": 1}"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(sniff_content(&le), Content::Utf16Le);
    let be: Vec<u8> = "{\"név\": 1}"
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect();
    assert_eq!(sniff_content(&be), Content::Utf16Be);
    let bin: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    assert_eq!(sniff_content(&bin), Content::Binary);
}
