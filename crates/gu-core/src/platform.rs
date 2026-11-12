//! The operating system GameUnite runs on (spec macOS/Android section 4).

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
#[ts(export)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
    Android,
}

pub const fn current() -> Platform {
    if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::MacOs
    } else if cfg!(target_os = "android") {
        Platform::Android
    } else {
        Platform::Linux
    }
}

impl Platform {
    /// Key of the per-platform data (`systems.json`, emulator catalogue).
    pub fn key(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::MacOs => "macos",
            Platform::Linux => "linux",
            Platform::Android => "android",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_is_the_host() {
        assert_eq!(current(), Platform::Windows);
        assert_eq!(current().key(), "windows");
    }
}
