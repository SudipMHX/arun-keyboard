#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flags = arun_desktop_lib::cli::parse_launch_flags(&args);
    if flags.show_version {
        println!("{}", arun_desktop_lib::cli::version_banner());
        return;
    }
    arun_desktop_lib::run_with_flags(flags);
}
