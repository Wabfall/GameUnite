//! Registers the Android project and the `padInfo` command with Tauri's build tooling.

const COMMANDS: &[&str] = &["padInfo"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
