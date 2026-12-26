use super::finish;
use crate::json_viewer_engine::{
    Format, JsonViewerEngine,
    navigation::tree::lines::Tok,
    query::matcher::{Scope, SearchEvent, SearchQuery, search_reader_with},
    storage::file::Mode,
};
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path, sync::atomic::AtomicBool};

fn open_fixture(name: &str, format: Format) -> (JsonViewerEngine, String) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let source = std::fs::read_to_string(&path).expect("read fixture");
    let mut doc = JsonViewerEngine::open_checked(&path, Mode::Mmap).expect("open fixture");
    finish(&mut doc);

    assert!(doc.skeleton.complete, "{name}: index incomplete");
    assert_eq!(
        doc.skeleton.error_count, 0,
        "{name}: {:?}",
        doc.skeleton.errors
    );
    assert_eq!(doc.config.format, format, "{name}: detected format");
    assert_eq!(doc.size(), source.len() as u64, "{name}: file size");

    (doc, source)
}

fn child_count(value: &Value) -> Option<usize> {
    match value {
        Value::Array(values) => Some(values.len()),
        Value::Object(values) => Some(values.len()),
        _ => None,
    }
}

fn token_kind(value: &Value) -> Tok {
    match value {
        Value::Array(_) | Value::Object(_) => Tok::Punct,
        Value::String(_) => Tok::Str,
        Value::Number(_) => Tok::Num,
        Value::Bool(_) | Value::Null => Tok::Lit,
    }
}

// Traverse the viewer's real expand/collapse and copy APIs rather than testing
// serde_json alone. Object member order comes from the file, not serde's map.
fn assert_children(
    doc: &mut JsonViewerEngine,
    parent: &[u64],
    parent_json_path: &str,
    value: &Value,
) {
    let count = child_count(value).expect("expected container");
    let hidden_root = doc.config.format == Format::Json;
    let first = if parent.is_empty() || (hidden_root && parent == [0]) {
        0
    } else {
        doc.row_of(parent).expect("visible parent") + 1
    };
    let rows = doc.visible(first, count);
    assert_eq!(rows.len(), count, "{parent_json_path}: visible children");
    let mut seen_keys = HashSet::new();

    for (ordinal, row) in rows.iter().enumerate() {
        let mut path = parent.to_vec();
        path.push(ordinal as u64);
        assert_eq!(row.path, path);
        assert_eq!(doc.path_at(first + ordinal as u64), Some(path.clone()));
        assert_eq!(doc.row_of(&path), Some(first + ordinal as u64));
        assert_eq!(row.depth, path.len() - (if hidden_root { 2 } else { 1 }));

        let (expected, expected_path) = match value {
            Value::Array(values) => {
                assert_eq!(row.key(), format!("[{ordinal}]"));
                assert_eq!(doc.copy_key(&path), None);
                (&values[ordinal], format!("{parent_json_path}[{ordinal}]"))
            }
            Value::Object(values) => {
                let key = row.key();
                assert!(seen_keys.insert(key), "duplicate displayed key: {key}");
                assert_eq!(doc.copy_key(&path).as_deref(), Some(key));
                (
                    values.get(key).expect("displayed key exists in fixture"),
                    format!("{parent_json_path}.{key}"),
                )
            }
            _ => unreachable!(),
        };

        assert_eq!(doc.json_path(&path), expected_path);
        assert_eq!(row.value_kind, token_kind(expected), "{expected_path}");
        assert_eq!(
            row.expandable,
            child_count(expected).is_some(),
            "{expected_path}"
        );
        let copied = doc.copy_value(&path).expect("copy complete value");
        let decoded: Value = serde_json::from_str(&copied).expect("copied value is valid JSON");
        assert_eq!(&decoded, expected, "{expected_path}");

        if let Value::String(text) = expected {
            // The tree preview decodes escaped quotes and backslashes, while
            // copy_value returns their original valid JSON representation.
            assert_eq!(row.value(), format!("\"{text}\""), "{expected_path}");
        }

        if let Some(children) = child_count(expected) {
            let before = doc.row_count();
            doc.expand(&path);
            assert_eq!(doc.row_count(), before + children as u64, "{expected_path}");
            assert_children(doc, &path, &expected_path, expected);
            doc.collapse(&path);
            assert_eq!(doc.row_count(), before, "{expected_path}: collapse");
        }
    }
}

fn formatted_text(doc: &mut JsonViewerEngine) -> String {
    let count = doc.pretty_count();
    assert!(count > 0, "complete indexed document has formatted rows");
    let rows = doc.pretty_visible(0, usize::try_from(count).unwrap());
    assert_eq!(rows.len() as u64, count);
    assert!(doc.pretty_visible(count, 1).is_empty());
    rows.iter()
        .map(|row| row.content.text())
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_raw_text(doc: &mut JsonViewerEngine, source: &str) {
    doc.enable_text();
    let expected: Vec<_> = source.split('\n').collect();
    assert_eq!(doc.text_count(), expected.len() as u64);
    let rows = doc.text_visible(0, expected.len(), 0, 1024);
    let actual: Vec<_> = rows.iter().map(|row| row.text.as_str()).collect();
    assert_eq!(actual, expected);
    doc.disable_text();
}

fn check_json(name: &str) -> (JsonViewerEngine, String) {
    let (mut doc, source) = open_fixture(name, Format::Json);
    let expected: Value = serde_json::from_str(&source).expect("valid fixture JSON");
    let top_level = child_count(&expected).expect("fixture is an array or object");

    assert_eq!(doc.row_count(), top_level as u64);
    assert_children(&mut doc, &[0], "$", &expected);

    assert_eq!(doc.row_count(), top_level as u64);
    assert!(doc.visible(top_level as u64, 1).is_empty());

    let formatted: Value =
        serde_json::from_str(&formatted_text(&mut doc)).expect("formatted view is valid JSON");
    assert_eq!(formatted, expected);
    assert_raw_text(&mut doc, &source);

    (doc, source)
}

fn assert_reveal(
    doc: &mut JsonViewerEngine,
    source: &str,
    needle: &str,
    expected_path: &str,
    expected: Value,
) {
    doc.collapse_all();
    let offset = source.find(needle).expect("needle present in fixture") as u64;
    let (row, path) = doc.reveal_offset(offset).expect("reveal matching value");
    assert_eq!(doc.json_path(&path), expected_path);
    assert_eq!(doc.path_at(row), Some(path.clone()));
    let visible = doc.visible(row, 1);
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].path, path);
    let copied = doc.copy_value(&path).expect("copy revealed value");
    assert_eq!(serde_json::from_str::<Value>(&copied).unwrap(), expected);

    let line = doc.pretty_locate(offset).expect("locate formatted line");
    assert!(doc.copy_pretty_row(line).unwrap().contains(needle));
}

fn search_offsets(source: &str, text: &str, case_insensitive: bool) -> Vec<u64> {
    let query = SearchQuery {
        text: text.into(),
        case_insensitive,
        scope: Scope::All,
    };
    let mut offsets = Vec::new();
    let mut done = None;
    let total = search_reader_with(
        source.as_bytes(),
        &query,
        usize::MAX,
        64,
        16,
        &AtomicBool::new(false),
        |event| match event {
            SearchEvent::Hits(hits) => offsets.extend(hits),
            SearchEvent::Done { total, .. } => done = Some(total),
            SearchEvent::Progress { .. } => {}
            SearchEvent::Failed(error) => panic!("search failed: {error}"),
        },
    )
    .expect("search fixture");
    assert_eq!(done, Some(total));
    assert_eq!(offsets.len() as u64, total);
    assert!(offsets.windows(2).all(|pair| pair[0] < pair[1]));
    offsets
}

#[test]
fn fixture_array() {
    let (mut doc, _) = check_json("array.json");
    assert_eq!(doc.row_count(), 3);
    let rows = doc.visible(0, 3);
    for (ordinal, row) in rows.iter().enumerate() {
        let copied = doc.copy_value(&row.path).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&copied).unwrap(),
            json!({"id": ordinal + 1})
        );
    }
}

#[test]
fn fixture_deep_nest() {
    let (mut doc, source) = check_json("deepNest.json");
    assert_reveal(
        &mut doc,
        &source,
        "editor",
        "$[0].user.profile.tags[1]",
        json!("editor"),
    );
}

#[test]
fn fixture_empty_array() {
    let (mut doc, _) = check_json("emptyArray.json");
    assert_eq!(doc.row_count(), 0);
    assert!(doc.visible(0, 1).is_empty());
    assert_eq!(doc.copy_pretty_row(0).as_deref(), Some("[]"));
}

#[test]
fn fixture_empty_object() {
    let (mut doc, _) = check_json("emptyObj.json");
    assert_eq!(doc.row_count(), 0);
    assert!(doc.visible(0, 1).is_empty());
    assert_eq!(doc.copy_pretty_row(0).as_deref(), Some("{}"));
}

#[test]
fn fixture_escaped_quotes() {
    let (mut doc, source) = check_json("escapedQuotes.json");
    let escaped = source.find(r#"\"hello\""#).unwrap() as u64;
    assert_eq!(search_offsets(&source, "\"hello\"", false), vec![escaped]);
    assert_reveal(
        &mut doc,
        &source,
        "hello",
        "$[0].text",
        json!("He said \"hello\" to me"),
    );
    assert_reveal(
        &mut doc,
        &source,
        "backslash",
        "$[1].text",
        json!("escaped \\ backslash"),
    );
}

#[test]
fn fixture_large_mixed_array() {
    let (mut doc, _) = check_json("largeMixedArray.json");
    let kinds: Vec<_> = doc.visible(0, 6).iter().map(|row| row.value_kind).collect();
    assert_eq!(
        kinds,
        vec![
            Tok::Num,
            Tok::Str,
            Tok::Lit,
            Tok::Lit,
            Tok::Punct,
            Tok::Punct
        ]
    );
}

#[test]
fn fixture_mixed_case() {
    let (_, source) = check_json("mixedCase.json");
    let sensitive: Vec<_> = source
        .match_indices("keyword")
        .map(|(i, _)| i as u64)
        .collect();
    let insensitive: Vec<_> = source
        .to_ascii_lowercase()
        .match_indices("keyword")
        .map(|(i, _)| i as u64)
        .collect();

    assert_eq!(sensitive.len(), 1);
    assert_eq!(insensitive.len(), 5);
    assert_eq!(search_offsets(&source, "keyword", false), sensitive);
    assert_eq!(search_offsets(&source, "keyword", true), insensitive);
}

#[test]
fn fixture_object() {
    let (mut doc, source) = check_json("obj.json");
    assert_eq!(doc.row_count(), 3);
    assert_reveal(&mut doc, &source, "apple", "$.name", json!("apple"));
}

#[test]
fn fixture_strings_with_comma() {
    let (mut doc, source) = check_json("stringsWithComma.json");
    assert_eq!(doc.row_count(), 3);
    assert_reveal(
        &mut doc,
        &source,
        "value,with,commas",
        "$[1].message",
        json!("value,with,commas"),
    );
}

#[test]
fn fixture_users_ndjson() {
    let (mut doc, source) = open_fixture("users.ndjson", Format::Ndjson);
    let records: Vec<Value> = source
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 3);
    assert_eq!(doc.row_count(), 3);
    assert_children(&mut doc, &[], "$", &Value::Array(records.clone()));
    assert_eq!(doc.row_count(), 3);

    // Pretty NDJSON is a sequence of top-level values, not one JSON array.
    let formatted = formatted_text(&mut doc);
    let actual: Vec<Value> = serde_json::Deserializer::from_str(&formatted)
        .into_iter::<Value>()
        .collect::<Result<_, _>>()
        .expect("formatted NDJSON records");
    assert_eq!(actual, records);
    assert_raw_text(&mut doc, &source);

    assert_reveal(
        &mut doc,
        &source,
        "Charlie",
        "$[2].user.name",
        json!("Charlie"),
    );
}

#[test]
fn fixture_very_nested() {
    let (mut doc, source) = check_json("veryNested.json");
    assert_reveal(
        &mut doc,
        &source,
        "Tower Bridge",
        "$.universe.galaxies[0].systems[0].star.planets[0].continents[0].countries[0].cities[0].details.landmarks[1].name",
        json!("Tower Bridge"),
    );
}
