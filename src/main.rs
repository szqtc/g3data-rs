// Rust links Windows binaries against the console subsystem by default, so a
// double-clicked `g3data-rs.exe` opened a console window behind the UI. Release
// builds switch to the GUI subsystem instead. Debug builds keep the console so
// `cargo run` still shows stdout, stderr and panic messages.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

//! The binary is a thin wrapper: everything lives in the library so the
//! interface can also be driven by the offscreen snapshot tests.

fn main() {
    g3data_rs::run();
}
