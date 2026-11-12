//! Entries of the Windows uninstall list (`…\CurrentVersion\Uninstall\*`, both registry views
//! and the user hive), read by `platform::uninstall_entries`.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct UninstallEntry {
    pub display_name: String,
    pub install_location: Option<PathBuf>,
    pub uninstall_string: Option<String>,
}
