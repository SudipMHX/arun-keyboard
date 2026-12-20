//! Tauri 2 host library for অরুণ : ARUN.

pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running অরুণ : ARUN");
}
