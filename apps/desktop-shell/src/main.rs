// Keeps a console window from opening alongside the release build on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    velora_desktop_shell::run()
}
