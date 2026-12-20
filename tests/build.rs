use std::path::PathBuf;
use std::process::Command;

const COMMON_CONTROLS_V6_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let manifest_path = out_dir.join("arun_tests.manifest");
    std::fs::write(&manifest_path, COMMON_CONTROLS_V6_MANIFEST).expect("write manifest");

    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-tests=/MANIFESTINPUT:{}",
            manifest_path.display()
        );
        return;
    }

    let rc_path = out_dir.join("arun_tests.rc");
    let manifest_escaped = manifest_path.to_string_lossy().replace('\\', "/");
    let rc_content = format!("1 24 \"{manifest_escaped}\"\n");
    std::fs::write(&rc_path, rc_content).expect("write resource script");

    let res_obj = out_dir.join("arun_tests_res.o");
    let status = Command::new("windres")
        .arg("--input")
        .arg(&rc_path)
        .arg("--output-format=coff")
        .arg("--output")
        .arg(&res_obj)
        .status()
        .expect("run windres for Common-Controls v6 manifest");
    assert!(status.success(), "windres exited with {status}");

    println!("cargo:rustc-link-arg-tests={}", res_obj.display());
}
