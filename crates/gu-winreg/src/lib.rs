//! Windows registry reads shared by the store detection and the emulator discovery.

use std::path::PathBuf;

/// One entry of the Windows uninstall list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallEntry {
    pub display_name: String,
    pub install_location: Option<PathBuf>,
    /// `DisplayIcon`: an executable, sometimes followed by `,0`.
    pub display_icon: Option<PathBuf>,
    pub uninstall_string: Option<String>,
}

#[cfg(windows)]
pub fn uninstall_entries() -> Vec<UninstallEntry> {
    use winreg::{enums::*, RegKey};
    const PATH: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut out = Vec::new();
    let roots = [
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, KEY_READ),
    ];
    for (hive, flags) in roots {
        let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(PATH, flags) else {
            continue;
        };
        for name in key.enum_keys().flatten() {
            let Ok(k) = key.open_subkey_with_flags(&name, flags) else {
                continue;
            };
            let Ok(display_name) = k.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let path = |name: &str| {
                k.get_value::<String, _>(name)
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| PathBuf::from(s.trim().trim_matches('"')))
            };
            out.push(UninstallEntry {
                display_name,
                install_location: path("InstallLocation"),
                display_icon: path("DisplayIcon"),
                uninstall_string: k.get_value("UninstallString").ok(),
            });
        }
    }
    out
}

#[cfg(not(windows))]
pub fn uninstall_entries() -> Vec<UninstallEntry> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_have_a_name_and_optional_paths() {
        let e = UninstallEntry {
            display_name: "X".into(),
            install_location: None,
            display_icon: None,
            uninstall_string: None,
        };
        assert_eq!(e.display_name, "X");
    }
}
