// Keep a console window from opening alongside the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = mirlow_lib::helper(&args) {
        std::process::exit(code);
    }
    mirlow_lib::run()
}
