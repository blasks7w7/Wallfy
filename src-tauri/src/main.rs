// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = wallfy_lib::cli(&args) {
        std::process::exit(code);
    }
    wallfy_lib::run()
}
