#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

#[cfg(windows)]
mod desktop;
#[cfg(windows)]
fn main() {
    desktop::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("DiskShelf is a Windows desktop application. Use cargo test for portable tests.");
    std::process::exit(1);
}
