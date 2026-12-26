use super::*;

#[test]
fn decodes_escapes_and_surrogates() {
    // `\uXXXX` sequences are assembled programmatically to keep the source file pure ASCII.
    let bs = '\\';
    let src = format!("\"a{bs}\"b{bs}{bs}c{bs}n{bs}u00e9{bs}ud83e{bs}udd80\"");
    let expected = format!("a\"b{bs}c\n{}{}", '\u{e9}', '\u{1F980}');
    assert_eq!(decode_string(src.as_bytes(), 0, 100), (expected, false));
}

#[test]
fn truncates_on_char_boundary() {
    let src = "\"ááá\"".as_bytes();
    let (s, cut) = decode_string(src, 0, 3);
    assert_eq!(s, "á");
    assert!(cut);
}

#[test]
fn key_segments() {
    assert_eq!(key_segment("email"), ".email");
    assert_eq!(key_segment("a b"), "['a b']");
    assert_eq!(key_segment("it's"), "['it\\'s']");
    assert_eq!(key_segment(""), "['']");
}

#[test]
fn value_after_key_skips_escaped_quote() {
    let src = br#"{"k\"x" :  42}"#;
    assert_eq!(value_after_key(src, 1), Some(11));
}
