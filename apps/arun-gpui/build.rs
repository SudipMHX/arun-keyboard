fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=resources/arun.rc");
    println!("cargo:rerun-if-changed=../../assets/icons/arun-icon.ico");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        embed_resource::compile("resources/arun.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("failed to compile ARUN Windows icon & version resources");
    }
}
