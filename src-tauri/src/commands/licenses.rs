//! Settings › About › Third-party licenses: the license texts of every library built into
//! GameUnite (`resources/THIRD-PARTY-LICENSES.txt`, written by `scripts/third-party-licenses.mjs`
//! before each build). Built into the binary rather than read from the installed resources: the
//! Android APK has no resource folder, and the text is the same everywhere.

const LICENSES: &str = include_str!("../../resources/THIRD-PARTY-LICENSES.txt");

#[tauri::command(async)]
pub fn third_party_licenses() -> &'static str {
    LICENSES
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_license_texts_are_built_in() {
        let text = super::third_party_licenses();
        assert!(
            text.starts_with("GameUnite: third-party software"),
            "{}",
            &text[..80]
        );
        assert!(text.contains("Rust crates"));
        assert!(text.len() > 100_000, "the full texts, not a summary");
    }
}
