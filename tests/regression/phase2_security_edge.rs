//! Phase 2 security, input hardening, and source-invariant regression tests.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_layouts::{parse_avrolayout_xml, LayoutError, MAX_LAYOUT_XML_BYTES};
use arun_phonetic::{AutoCorrectDict, PhoneticError};
use arun_predict::{CustomDictionary, WordDictionary};

static P2_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = P2_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("arun_p2_{label}_{}_{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn avrolayout_xml_parser_rejects_xxe_dtd_oversized_and_malformed_inputs() {
    // <!DOCTYPE rejection (XXE / external DTD defense)
    let doctype_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE Layout SYSTEM "http://127.0.0.1/evil.dtd">
<Layout><AvroKeyboardVersion>5</AvroKeyboardVersion><KeyData></KeyData></Layout>"#;
    assert!(matches!(
        parse_avrolayout_xml("evil", doctype_xml),
        Err(LayoutError::XmlParse(_))
    ));

    // <!ENTITY rejection (Billion Laughs / entity expansion defense)
    let entity_xml = r#"<Layout>
<!ENTITY lol "lol">
<AvroKeyboardVersion>5</AvroKeyboardVersion><KeyData></KeyData></Layout>"#;
    assert!(matches!(
        parse_avrolayout_xml("entity", entity_xml),
        Err(LayoutError::XmlParse(_))
    ));

    // Oversized payload > 10 MiB rejected before full DOM parse.
    let huge = " ".repeat(MAX_LAYOUT_XML_BYTES + 1);
    assert!(matches!(
        parse_avrolayout_xml("huge", &huge),
        Err(LayoutError::XmlParse(_))
    ));

    // Mismatched tags rejected cleanly.
    let mismatched = "<Layout><AvroKeyboardVersion>5</Wrong></Layout>";
    assert!(matches!(
        parse_avrolayout_xml("mismatch", mismatched),
        Err(LayoutError::XmlParse(_))
    ));

    // Empty / missing version rejected cleanly.
    assert!(matches!(
        parse_avrolayout_xml("empty", ""),
        Err(LayoutError::UnsupportedVersion(_))
    ));
}

#[test]
fn autocorrect_and_custom_dictionary_handle_malformed_duplicates_and_atomic_cleanup() {
    // Malformed line without space separator returns typed DictionaryLoad error.
    let err = AutoCorrectDict::from_str_dct("valid val\nmalformed_no_space\n").unwrap_err();
    assert!(matches!(err, PhoneticError::DictionaryLoad(_)));

    // Duplicate keys overwrite deterministically (last wins) and comments/BOM are skipped.
    let parsed = AutoCorrectDict::from_str_dct("\u{FEFF}/ comment\n\nfoo bar\nfoo baz\n").unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed.get("foo"), Some("baz"));

    // CustomDictionary deduplicates, normalizes nukta sequences, and leaves no .dat.tmp behind.
    let dir = temp_dir("custom_dict");
    let path = dir.join("CustomSpellingDictionary.dat");
    let mut custom = CustomDictionary::load_from_str("// comment\n\nঅরুণ\nঅরুণ\nপাড়\nপাড\u{09BC}\n");
    assert!(custom.contains("অরুণ"));
    assert!(custom.contains("পাড়"));
    custom.add("বাংলা");
    custom.save_atomic(&path).expect("save custom dict");

    let entries: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["CustomSpellingDictionary.dat".to_string()]);

    let reloaded = CustomDictionary::load_or_empty(&path).expect("reload custom dict");
    assert_eq!(reloaded, custom);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn static_source_invariants_hold_for_phase2_crates() {
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let bijoy_path = workspace_root
        .join("crates")
        .join("arun-core")
        .join("src")
        .join("bijoy.rs");
    let bijoy_bytes = std::fs::read(&bijoy_path).expect("read bijoy.rs");
    // No literal UTF-8 U+FFFD replacement bytes (\xEF\xBF\xBD) anywhere in bijoy.rs.
    assert!(
        !bijoy_bytes.windows(3).any(|w| w == [0xEF, 0xBF, 0xBD]),
        "literal U+FFFD replacement character detected in bijoy.rs"
    );

    // Ensure no placeholder macros or keystroke debug output in crates/.
    let crates_dir = workspace_root.join("crates");
    let mut stack = vec![crates_dir];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(
                    !text.contains("OutputDebugString"),
                    "forbidden OutputDebugString in {}",
                    path.display()
                );
                assert!(
                    !text.contains("LowLevelHooksTimeout"),
                    "forbidden LowLevelHooksTimeout in {}",
                    path.display()
                );
                // Check non-test/non-doc lines for todo! / unimplemented!
                let mut in_tests = false;
                for (ln, line) in text.lines().enumerate() {
                    if line.contains("#[cfg(test)]") {
                        in_tests = true;
                    }
                    if !in_tests && !line.trim_start().starts_with("//") {
                        assert!(
                            !line.contains("todo!(") && !line.contains("unimplemented!("),
                            "placeholder macro at {}:{}",
                            path.display(),
                            ln + 1
                        );
                    }
                }
            }
        }
    }

    // Sanity check Database.db3 read-only load still succeeds via WordDictionary.
    let db_path = workspace_root
        .join("assets")
        .join("dictionaries")
        .join("Database.db3");
    let dict = WordDictionary::load_from_sqlite(db_path).expect("Database.db3 loads read-only");
    assert_eq!(dict.stats().total_words, 159_426);
}
