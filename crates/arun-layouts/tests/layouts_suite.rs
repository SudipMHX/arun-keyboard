use arun_core::TextEditDelta;
use arun_layouts::{
    decode_html_entities, list_builtins, load_builtin, load_builtin_by_id, parse_avrolayout_xml,
    BuiltInLayout, KeyCode, LayoutEngine, LayoutError, LayoutOptions, LayoutStyle, Modifiers,
    MAX_LAYOUT_XML_BYTES,
};

#[test]
fn all_five_bundled_layouts_parse_and_have_metadata() {
    let builtins = list_builtins();
    assert_eq!(builtins.len(), 5);

    for &preset in builtins {
        let def = load_builtin(preset).expect("bundled layout must parse cleanly");
        assert_eq!(def.id, preset.id());
        assert_eq!(def.metadata.avro_version, 5);
        assert!(!def.metadata.name.is_empty());
        assert!(!def.keys.is_empty());
    }

    assert_eq!(
        load_builtin_by_id("Probhat").unwrap().metadata.name,
        "Probhat"
    );
    assert_eq!(
        load_builtin_by_id("National (Jatiya)")
            .unwrap()
            .metadata
            .name,
        "National (Jatiya)"
    );
    assert_eq!(
        load_builtin_by_id("Munir Optima (uni)")
            .unwrap()
            .metadata
            .name,
        "Munir Optima (uni)"
    );
    assert_eq!(
        load_builtin_by_id("Avro Easy").unwrap().metadata.name,
        "Avro Easy"
    );
    assert_eq!(
        load_builtin_by_id("Bornona").unwrap().metadata.name,
        "Bornona"
    );
    assert!(matches!(
        load_builtin_by_id("nonexistent"),
        Err(LayoutError::NotFound(_))
    ));
}

#[test]
fn probhat_html_entities_and_special_keys_decode_properly() {
    let def = load_builtin(BuiltInLayout::Probhat).unwrap();
    // Key_OEM7_Normal = &apos; -> "'", Key_OEM7_Shift = &quot; -> "\""
    assert_eq!(
        def.lookup(KeyCode::Oem7, Modifiers::default(), true),
        Some("'")
    );
    assert_eq!(
        def.lookup(
            KeyCode::Oem7,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
            true
        ),
        Some("\"")
    );
    // Probhat Key_OEM3_Normal = ZWJ (\u{200D})
    assert_eq!(
        def.lookup(KeyCode::Oem3, Modifiers::default(), true),
        Some("\u{200D}")
    );
    // Probhat Key_OEM5_Normal = ZWNJ (\u{200C})
    assert_eq!(
        def.lookup(KeyCode::Oem5, Modifiers::default(), true),
        Some("\u{200C}")
    );
}

#[test]
fn munir_optima_conjunct_and_avro_easy_ref_rofola_jofola_load() {
    let munir = load_builtin(BuiltInLayout::MunirOptima).unwrap();
    assert_eq!(
        munir.lookup(
            KeyCode::R,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
            true
        ),
        Some("ক্ষ")
    );

    let easy = load_builtin(BuiltInLayout::AvroEasy).unwrap();
    assert_eq!(
        easy.lookup(
            KeyCode::Z,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
            true
        ),
        Some("র্")
    );
    assert_eq!(
        easy.lookup(KeyCode::X, Modifiers::default(), true),
        Some("্র")
    );
    assert_eq!(
        easy.lookup(
            KeyCode::X,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
            true
        ),
        Some("্য")
    );
}

#[test]
fn xml_parser_migrates_v4_key_names_and_preserves_literal_spaces() {
    let v4_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<Layout>
  <AvroKeyboardVersion>4</AvroKeyboardVersion>
  <LayoutName><![CDATA[Legacy V4]]></LayoutName>
  <LayoutVersion><![CDATA[1.0]]></LayoutVersion>
  <DeveloperName><![CDATA[Test]]></DeveloperName>
  <DeveloperComment><![CDATA[V4 test]]></DeveloperComment>
  <KeyData>
    <K_Normal><![CDATA[ক]]></K_Normal>
    <K_Shift><![CDATA[ ]]></K_Shift>
    <Num1><![CDATA[১]]></Num1>
  </KeyData>
</Layout>"#;

    let def = parse_avrolayout_xml("legacy", v4_xml).unwrap();
    assert_eq!(def.metadata.avro_version, 4);
    assert_eq!(
        def.lookup(KeyCode::K, Modifiers::default(), true),
        Some("ক")
    );
    // Literal single-space CDATA must NOT be trimmed away
    assert_eq!(
        def.lookup(
            KeyCode::K,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
            true
        ),
        Some(" ")
    );
    assert_eq!(
        def.lookup(KeyCode::Num1, Modifiers::default(), true),
        Some("১")
    );
}

#[test]
fn xml_parser_rejects_oversized_doctype_entity_and_bad_versions() {
    let oversized = "a".repeat(MAX_LAYOUT_XML_BYTES + 1);
    assert!(matches!(
        parse_avrolayout_xml("big", &oversized),
        Err(LayoutError::XmlParse(_))
    ));

    let with_doctype = r#"<?xml version="1.0"?><!DOCTYPE foo [<!ENTITY xxe "bad">]><Layout><AvroKeyboardVersion>5</AvroKeyboardVersion></Layout>"#;
    assert!(matches!(
        parse_avrolayout_xml("xxe", with_doctype),
        Err(LayoutError::XmlParse(_))
    ));

    let with_entity = r#"<?xml version="1.0"?><!ENTITY xxe "bad"><Layout><AvroKeyboardVersion>5</AvroKeyboardVersion></Layout>"#;
    assert!(matches!(
        parse_avrolayout_xml("xxe2", with_entity),
        Err(LayoutError::XmlParse(_))
    ));

    let bad_ver = r#"<Layout><AvroKeyboardVersion>3</AvroKeyboardVersion></Layout>"#;
    assert!(matches!(
        parse_avrolayout_xml("v3", bad_ver),
        Err(LayoutError::UnsupportedVersion(_))
    ));

    let malformed = r#"<Layout><AvroKeyboardVersion>5</Layout>"#;
    assert!(matches!(
        parse_avrolayout_xml("bad", malformed),
        Err(LayoutError::XmlParse(_))
    ));
}

#[test]
fn html_entity_decoder_handles_named_and_numeric_entities() {
    assert_eq!(
        decode_html_entities("&apos;&quot;&lt;&gt;&amp;&#x995;&#2453;"),
        "'\"<>&কক"
    );
}

#[test]
fn modern_mode_dead_key_vowel_formatting_and_word_boundary() {
    let probhat = load_builtin(BuiltInLayout::Probhat).unwrap();
    let mut engine = LayoutEngine::new(probhat, LayoutStyle::Modern);

    // At word boundary (after Space), typing Kar (A = া) becomes independent vowel (আ)
    engine.on_word_boundary();
    let d1 = engine
        .process_key(KeyCode::A, Modifiers::default())
        .unwrap();
    assert_eq!(d1.insert, "আ");

    // DeadKey remains active: typing I (ি) becomes ই
    let d2 = engine
        .process_key(KeyCode::I, Modifiers::default())
        .unwrap();
    assert_eq!(d2.insert, "ই");

    // Now type consonant K (ক) -> clears DeadKey, then A (া) -> Kar া
    engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap();
    let d4 = engine
        .process_key(KeyCode::A, Modifiers::default())
        .unwrap();
    assert_eq!(d4.insert, "া");
    assert_eq!(engine.committed_text(), "আইকা");
}

#[test]
fn modern_mode_probhat_ami_and_vowel_formatting_disabled() {
    let probhat = load_builtin(BuiltInLayout::Probhat).unwrap();
    let mut engine = LayoutEngine::new(probhat.clone(), LayoutStyle::Modern);

    // Probhat: Shift+V=ঋ, V=আ; M=ম, I=ি
    engine.on_word_boundary();
    engine
        .process_key(KeyCode::A, Modifiers::default())
        .unwrap(); // dead_key -> আ
    engine
        .process_key(KeyCode::M, Modifiers::default())
        .unwrap(); // ম
    engine
        .process_key(KeyCode::I, Modifiers::default())
        .unwrap(); // ি
    assert_eq!(engine.committed_text(), "আমি");

    // With vowel_formatting = false, dead_key does NOT turn া into আ
    let mut no_vf = LayoutEngine::with_options(
        probhat,
        LayoutOptions {
            vowel_formatting: false,
            ..Default::default()
        },
    );
    no_vf.on_word_boundary();
    let d = no_vf.process_key(KeyCode::A, Modifiers::default()).unwrap();
    assert_eq!(d.insert, "া");
}

#[test]
fn modern_mode_hasanta_plus_kar_and_hasanta_plus_hasanta_zwnj() {
    let probhat = load_builtin(BuiltInLayout::Probhat).unwrap();
    let mut engine = LayoutEngine::new(probhat, LayoutStyle::Modern);

    // Probhat: K=ক, OEM2(/)=্, A=া -> ক + ্ + া => deletes ্, emits আ => কা? Wait: কআ!
    engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap();
    engine
        .process_key(KeyCode::Oem2, Modifiers::default())
        .unwrap();
    let d = engine
        .process_key(KeyCode::A, Modifiers::default())
        .unwrap();
    assert_eq!(
        d,
        TextEditDelta {
            backspaces: 1,
            insert: "আ".into(),
        }
    );
    assert_eq!(engine.committed_text(), "কআ");

    // Hasanta + Hasanta -> ZWNJ (ক্‌ষ)
    engine.reset();
    engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap();
    engine
        .process_key(KeyCode::Oem2, Modifiers::default())
        .unwrap();
    let zwnj_d = engine
        .process_key(KeyCode::Oem2, Modifiers::default())
        .unwrap();
    assert_eq!(zwnj_d.insert, "\u{200C}");
    assert_eq!(engine.committed_text(), "ক্\u{200C}");
}

#[test]
fn modern_mode_automatically_fixes_chandrabindu_order() {
    let probhat = load_builtin(BuiltInLayout::Probhat).unwrap();
    let mut engine = LayoutEngine::new(probhat, LayoutStyle::Modern);

    // Probhat: C=চ, Shift+Period=ঁ, A=া -> চাঁ
    engine
        .process_key(KeyCode::C, Modifiers::default())
        .unwrap();
    engine
        .process_key(
            KeyCode::Period,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
        )
        .unwrap();
    let swap = engine
        .process_key(KeyCode::A, Modifiers::default())
        .unwrap();
    assert_eq!(
        swap,
        TextEditDelta {
            backspaces: 1,
            insert: "া\u{0981}".into(),
        }
    );
    assert_eq!(engine.committed_text(), "চাঁ");
}

#[test]
fn modern_mode_old_style_reph_and_ra_jofola() {
    let easy = load_builtin(BuiltInLayout::AvroEasy).unwrap();
    let mut engine = LayoutEngine::new(easy, LayoutStyle::Modern);

    // Avro Easy: K=ক, M=ম, Shift+Z=র্ (Reph) -> কর্ম
    engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap();
    engine
        .process_key(KeyCode::M, Modifiers::default())
        .unwrap();
    let reph_d = engine
        .process_key(
            KeyCode::Z,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(
        reph_d,
        TextEditDelta {
            backspaces: 1,
            insert: "র্ম".into(),
        }
    );
    assert_eq!(engine.committed_text(), "কর্ম");

    // Conjunct + kar Reph: ক + ্ + ত + ি + র্ -> র্তি? No, র্ক্তি (ক+্+ত+ি -> র+্+ক+্+ত+ি)
    // In Avro Easy: K=ক, H=্, U=ত, F=ি, Shift+Z=র্
    engine.reset();
    engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap(); // ক
    engine
        .process_key(KeyCode::H, Modifiers::default())
        .unwrap(); // ্
    engine
        .process_key(KeyCode::U, Modifiers::default())
        .unwrap(); // ত
    engine
        .process_key(KeyCode::F, Modifiers::default())
        .unwrap(); // ি
    let conj_reph = engine
        .process_key(
            KeyCode::Z,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(
        conj_reph,
        TextEditDelta {
            backspaces: 4,
            insert: "র্ক্তি".into(),
        }
    );
    assert_eq!(engine.committed_text(), "র্ক্তি");

    // Ra-Jofola: Avro Easy R=র, Shift+X=্য -> র + ZWJ + ্ + য
    engine.reset();
    engine
        .process_key(KeyCode::R, Modifiers::default())
        .unwrap();
    let jof = engine
        .process_key(
            KeyCode::X,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(jof.insert, "\u{200D}্য");
    assert_eq!(engine.committed_text(), "র\u{200D}্য");
}

#[test]
fn old_style_mode_buffers_prebase_kars_across_conjuncts_and_composes_o_ou() {
    let probhat = load_builtin(BuiltInLayout::Probhat).unwrap();
    let mut engine = LayoutEngine::new(probhat, LayoutStyle::OldStyle);

    // Probhat: I=ি, K=ক, OEM2=্, S=স -> ক্সি (typed as ি + ক + ্ + স)
    let d_kar = engine
        .process_key(KeyCode::I, Modifiers::default())
        .unwrap();
    assert_eq!(d_kar, TextEditDelta::default()); // buffered!

    let d_k = engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap();
    assert_eq!(d_k.insert, "কি");

    // Now test across Hasanta: ি + ক + ্ + ক -> ক্কি
    engine.reset();
    assert_eq!(
        engine
            .process_key(KeyCode::I, Modifiers::default())
            .unwrap(),
        TextEditDelta::default()
    );
    assert_eq!(
        engine
            .process_key(KeyCode::K, Modifiers::default())
            .unwrap()
            .insert,
        "কি"
    );
    // Erase 'ি' via Hasanta right after ি -> converts back to buffered ি + emits ্!
    let d_h = engine
        .process_key(KeyCode::Oem2, Modifiers::default())
        .unwrap();
    assert_eq!(
        d_h,
        TextEditDelta {
            backspaces: 1,
            insert: "্".into(),
        }
    );
    let d_k2 = engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap();
    assert_eq!(d_k2.insert, "কি");
    assert_eq!(engine.committed_text(), "ক্কি");

    // Double press of ে emits literal ে; ে + ক + া -> কো!
    engine.reset();
    engine
        .process_key(KeyCode::Oem4, Modifiers::default())
        .unwrap(); // ে buffered
    engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap(); // কে
    let d_o = engine
        .process_key(KeyCode::A, Modifiers::default())
        .unwrap(); // া -> ো
    assert_eq!(
        d_o,
        TextEditDelta {
            backspaces: 1,
            insert: "ো".into(),
        }
    );
    assert_eq!(engine.committed_text(), "কো");
}

#[test]
fn old_style_mode_reorders_jofola_and_rofola_before_trailing_kar() {
    let easy = load_builtin(BuiltInLayout::AvroEasy).unwrap();
    let mut engine = LayoutEngine::new(easy, LayoutStyle::OldStyle);

    // Avro Easy: K=ক, G=া, Shift+X=্য -> ক + া + ্য => ক্য + া = ক্যা
    engine
        .process_key(KeyCode::K, Modifiers::default())
        .unwrap();
    engine
        .process_key(KeyCode::G, Modifiers::default())
        .unwrap();
    let jof = engine
        .process_key(
            KeyCode::X,
            Modifiers {
                true_shift: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(
        jof,
        TextEditDelta {
            backspaces: 1,
            insert: "্যা".into(),
        }
    );
    assert_eq!(engine.committed_text(), "ক্যা");

    // Rofola after kar: P=প, G=া, X=্র -> প্রা
    engine.reset();
    engine
        .process_key(KeyCode::P, Modifiers::default())
        .unwrap();
    engine
        .process_key(KeyCode::G, Modifiers::default())
        .unwrap();
    let rof = engine
        .process_key(KeyCode::X, Modifiers::default())
        .unwrap();
    assert_eq!(
        rof,
        TextEditDelta {
            backspaces: 1,
            insert: "্রা".into(),
        }
    );
    assert_eq!(engine.committed_text(), "প্রা");
}
