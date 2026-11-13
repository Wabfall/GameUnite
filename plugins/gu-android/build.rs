//! Registers the Android project and the plugin's commands with Tauri's build tooling.

const COMMANDS: &[&str] = &[
    "padInfo",
    "filesDir",
    "setHomeApp",
    "secretSet",
    "secretGet",
    "secretDelete",
    "launchIntent",
    "usageTime",
    "packages",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
