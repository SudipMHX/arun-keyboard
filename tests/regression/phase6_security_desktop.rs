//! Phase 6 security, path-traversal, XXE/DTD, password-field OSK guard,
//! input validation, non-activating overlay, and frontend stub regression tests.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use arun_runtime::services::{
    add_personal_word, import_avrolayout_xml, process_osk_inject_text, process_osk_send_key,
    remove_autocorrect_entry, upsert_autocorrect_entry,
};
use arun_runtime::state::AppState;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arun_phase6_sec_{label}_{}_{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn collect_files_with_exts(dir: PathBuf, exts: &[&str], out: &mut Vec<PathBuf>) {
    if !dir.exists() {
        return;
    }
    let mut stack = vec![dir];
    while let Some(cur) = stack.pop() {
        for entry in std::fs::read_dir(&cur).expect("read directory") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if matches!(name, "node_modules" | "dist" | "target") {
                    continue;
                }
                stack.push(path);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| exts.contains(&ext))
            {
                out.push(path);
            }
        }
    }
}

#[test]
fn import_avrolayout_xml_rejects_traversal_xxe_dtd_and_oversized_without_touching_disk() {
    let dir = temp_dir("layout_sec");
    let state = AppState::initialize(dir.join("config.json"), None).expect("init AppState");

    let valid_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<Layout>
  <AvroKeyboardVersion>5</AvroKeyboardVersion>
  <LayoutName>Safe Layout</LayoutName>
  <KeyData>
    <Key_K_Normal><![CDATA[ক]]></Key_K_Normal>
  </KeyData>
</Layout>"#;

    // 1. Path traversal, drive letters, separators, null bytes, empty, and built-in overwrites
    for bad_name in [
        "../../../evil.avrolayout",
        "..\\evil.avrolayout",
        "subdir/evil.avrolayout",
        "subdir\\evil.avrolayout",
        "C:evil.avrolayout",
        "bad\0name.avrolayout",
        "",
        "   ",
        "!!!.avrolayout",
        "probhat.avrolayout",
        "avrophonetic.avrolayout",
    ] {
        assert!(
            import_avrolayout_xml(&state, bad_name, valid_xml).is_err(),
            "expected import_avrolayout_xml to reject filename {bad_name:?}"
        );
    }

    // 2. XXE / DOCTYPE / ENTITY injection payloads
    let doctype_xml = r#"<?xml version="1.0"?>
<!DOCTYPE Layout [ <!ENTITY xxe SYSTEM "file:///C:/Windows/win.ini"> ]>
<Layout><LayoutName>&xxe;</LayoutName><KeyData><Key_K_Normal>ক</Key_K_Normal></KeyData></Layout>"#;
    assert!(import_avrolayout_xml(&state, "xxe_test.avrolayout", doctype_xml).is_err());

    let entity_only_xml =
        r#"<Layout><!ENTITY evil "x"><KeyData><Key_K_Normal>ক</Key_K_Normal></KeyData></Layout>"#;
    assert!(import_avrolayout_xml(&state, "entity_test.avrolayout", entity_only_xml).is_err());

    // 3. Oversized (> 10 MiB) XML rejected before disk write
    let oversized_pad = "ক".repeat((10 * 1024 * 1024) + 128);
    let oversized_xml =
        format!("<Layout><LayoutName>Big</LayoutName><KeyData><Key_K_Normal>{oversized_pad}</Key_K_Normal></KeyData></Layout>");
    assert!(import_avrolayout_xml(&state, "oversized.avrolayout", &oversized_xml).is_err());

    // 4. Malformed XML rejected before disk write
    assert!(
        import_avrolayout_xml(&state, "broken.avrolayout", "<Layout><KeyData></Layout>").is_err()
    );

    // layouts_dir must remain untouched (non-existent or empty)
    if state.layouts_dir.exists() {
        assert_eq!(
            std::fs::read_dir(&state.layouts_dir)
                .expect("read layouts_dir")
                .count(),
            0
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn osk_blocks_password_fields_and_dictionary_inputs_reject_malformed_values() {
    let dir = temp_dir("osk_dict_sec");
    let db_path = dir.join("data").join("learning.db");
    let state =
        AppState::initialize(dir.join("config.json"), Some(&db_path)).expect("init AppState");

    // Password-field guard blocks OSK text injection even when a composition buffer exists
    {
        let mut ime = state.ime_composition.lock().expect("lock ime");
        ime.is_password_field = true;
    }
    assert!(process_osk_inject_text(&state, "বাংলা").is_err());
    assert!(process_osk_inject_text(&state, "").is_err());
    assert!(process_osk_send_key(&state, "escape").is_err());
    assert!(process_osk_send_key(&state, "").is_err());

    // Personal dictionary rejects empty/whitespace inputs cleanly
    assert!(add_personal_word(&state, "").is_err());
    assert!(add_personal_word(&state, "   ").is_err());
    assert!(!dir.join("data").join("personal_dict.txt").exists());

    // AutoCorrect rejects empty, whitespace keys, comment-prefixed keys, and multiline replacements
    assert!(upsert_autocorrect_entry(&state, "", "অ").is_err());
    assert!(upsert_autocorrect_entry(&state, "bad key", "অ").is_err());
    assert!(upsert_autocorrect_entry(&state, "/comment", "অ").is_err());
    assert!(upsert_autocorrect_entry(&state, "ok", "").is_err());
    assert!(upsert_autocorrect_entry(&state, "ok", "অ\nআ").is_err());
    assert!(remove_autocorrect_entry(&state, "   ").is_err());
    assert!(!state.autocorrect_custom_path.exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn personal_dictionary_rejects_control_chars_and_comment_prefix() {
    let dir = temp_dir("personal_dict_ctrl");
    let db_path = dir.join("data").join("learning.db");
    let state =
        AppState::initialize(dir.join("config.json"), Some(&db_path)).expect("init AppState");

    assert!(add_personal_word(&state, "বাংলা\nশব্দ").is_err());
    assert!(add_personal_word(&state, "বাংলা\rশব্দ").is_err());
    assert!(add_personal_word(&state, "বাংলা\0শব্দ").is_err());
    assert!(add_personal_word(&state, "/comment").is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn static_security_and_ui_invariants_hold_for_phase6() {
    let root = workspace_root();

    // 1. Verify zero non-test unwrap/todo/unimplemented/LowLevelHooksTimeout/OutputDebugString
    let mut rust_sources = Vec::new();
    collect_files_with_exts(root.join("crates"), &["rs"], &mut rust_sources);
    collect_files_with_exts(
        root.join("apps").join("arun-gpui").join("src"),
        &["rs"],
        &mut rust_sources,
    );
    assert!(!rust_sources.is_empty());

    for path in &rust_sources {
        if path.components().any(|c| c.as_os_str() == "tests") {
            continue;
        }
        let src = std::fs::read_to_string(path).expect("read rust source");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(&src);
        for (idx, line) in prod.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            assert!(
                !trimmed.contains(".unwrap("),
                "non-test .unwrap() at {}:{}",
                path.display(),
                idx + 1
            );
            assert!(
                !trimmed.contains("todo!(") && !trimmed.contains("unimplemented!("),
                "placeholder macro at {}:{}",
                path.display(),
                idx + 1
            );
            assert!(
                !trimmed.contains("LowLevelHooksTimeout") && !trimmed.contains("OutputDebugString"),
                "forbidden Windows call at {}:{}",
                path.display(),
                idx + 1
            );
        }
    }

    // 2. Verify Win32 non-activating overlay styling in crates/arun-hook/src/window.rs
    let window_rs = std::fs::read_to_string(
        root.join("crates")
            .join("arun-hook")
            .join("src")
            .join("window.rs"),
    )
    .expect("read window.rs");
    for required in [
        "WS_EX_NOACTIVATE",
        "WS_EX_TOOLWINDOW",
        "WS_EX_TOPMOST",
        "WM_MOUSEACTIVATE",
        "MA_NOACTIVATE",
        "SWP_NOACTIVATE",
    ] {
        assert!(window_rs.contains(required), "window.rs missing {required}");
    }

    // 3. Verify all 4 floating overlays are configured non-activating and registered with hook filter
    let ime_worker_rs = std::fs::read_to_string(
        root.join("crates")
            .join("arun-runtime")
            .join("src")
            .join("ime_worker.rs"),
    )
    .expect("read arun-runtime/src/ime_worker.rs");
    let events_rs = std::fs::read_to_string(
        root.join("crates")
            .join("arun-runtime")
            .join("src")
            .join("events.rs"),
    )
    .expect("read arun-runtime/src/events.rs");
    for required in [
        "handles.register_with_filter(&filter)",
        "configure_non_activating_overlay(hwnd)",
        "handles.candidate.load",
        "handles.voice.load",
        "handles.topbar.load",
        "handles.osk.load",
    ] {
        assert!(
            ime_worker_rs.contains(required),
            "ime_worker.rs missing {required}"
        );
    }
    assert!(events_rs.contains("filter.register_arun_hwnd(hwnd)"));

    // 4. Verify GPUI window manager configures all 4 overlays with WindowKind::PopUp and focus: false
    let gpui_windows = std::fs::read_to_string(
        root.join("apps")
            .join("arun-gpui")
            .join("src")
            .join("ui")
            .join("windows")
            .join("mod.rs"),
    )
    .expect("read apps/arun-gpui/src/ui/windows/mod.rs");
    for required in [
        "CandidateWindowView",
        "VoicePillWindowView",
        "TopBarWindowView",
        "OskWindowView",
        "focus: false",
        "show: false",
        "WindowKind::PopUp",
        "configure_overlay_hwnd",
    ] {
        assert!(gpui_windows.contains(required), "windows/mod.rs missing {required}");
    }

    // 5. Verify FloatingTopBar & OnScreenKeyboard enforce non-activating views & no Phase 6 stub notices remain
    let gpui_windows_dir = root.join("apps").join("arun-gpui").join("src").join("ui").join("windows");
    let mut gpui_rs = Vec::new();
    collect_files_with_exts(root.join("apps").join("arun-gpui").join("src"), &["rs"], &mut gpui_rs);
    for overlay in ["topbar_window.rs", "osk_window.rs", "candidate_window.rs", "voice_window.rs"] {
        assert!(gpui_windows_dir.join(overlay).is_file(), "missing {overlay}");
    }
    for path in gpui_rs {
        let src = std::fs::read_to_string(&path).expect("read gpui source");
        assert!(
            !src.contains("Scheduled for Phase 6"),
            "stub notice found in {}",
            path.display()
        );
    }
}
