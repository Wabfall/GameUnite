//! Registers the Android project and the plugin's commands with Tauri's build tooling.

const COMMANDS: &[&str] = &[
    "padInfo",
    "filesDir",
    "setHomeApp",
    "setImmersive",
    "setOrientation",
    "secretSet",
    "secretGet",
    "secretDelete",
    "launchIntent",
    "usageTime",
    "packages",
    "pickFolder",
    "listTree",
    "readHead",
    "filePath",
    "apps",
    "appIcon",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
