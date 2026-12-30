//! "Start with Windows" (spec §11): the value `GameUnite` of the user's `Run` key.

use std::path::Path;

pub const VALUE_NAME: &str = "GameUnite";

pub trait RunKey {
    fn get(&self) -> Option<String>;
    fn set(&self, command: &str) -> std::io::Result<()>;
    fn remove(&self) -> std::io::Result<()>;
}

pub fn command_line(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Makes the value follow the setting; true when something was written. Off, an entry that
/// starts another executable (another copy of GameUnite) is left alone.
pub fn sync(key: &dyn RunKey, want: bool, exe: &Path) -> std::io::Result<bool> {
    let cmd = command_line(exe);
    let cur = key.get();
    if want {
        if cur.as_deref() == Some(cmd.as_str()) {
            return Ok(false);
        }
        key.set(&cmd)?;
        return Ok(true);
    }
    match cur {
        Some(c) if c.eq_ignore_ascii_case(&cmd) => {
            key.remove()?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
#[cfg(windows)]
pub struct UserRunKey;

#[cfg(windows)]
impl UserRunKey {
    const PATH: &'static str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn open(write: bool) -> std::io::Result<winreg::RegKey> {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        if write {
            hkcu.create_subkey(Self::PATH).map(|(k, _)| k)
        } else {
            hkcu.open_subkey_with_flags(Self::PATH, KEY_READ)
        }
    }
}

#[cfg(windows)]
impl RunKey for UserRunKey {
    fn get(&self) -> Option<String> {
        Self::open(false).ok()?.get_value(VALUE_NAME).ok()
    }

    fn set(&self, command: &str) -> std::io::Result<()> {
        Self::open(true)?.set_value(VALUE_NAME, &command.to_string())
    }

    fn remove(&self) -> std::io::Result<()> {
        match Self::open(true)?.delete_value(VALUE_NAME) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}

/// A login item (macOS `SMAppService`, Linux XDG entry in L1): enabled or not, register and
/// unregister. Tested with a fake.
pub trait LoginItem {
    fn is_enabled(&self) -> bool;
    fn register(&self) -> std::io::Result<()>;
    fn unregister(&self) -> std::io::Result<()>;
}

/// Makes the login item follow the setting; true when it changed.
pub fn sync_login(item: &dyn LoginItem, want: bool) -> std::io::Result<bool> {
    if item.is_enabled() == want {
        return Ok(false);
    }
    if want {
        item.register()?;
    } else {
        item.unregister()?;
    }
    Ok(true)
}

/// The macOS Login Item (System Settings › General › Login Items), macOS 13+.
#[cfg(target_os = "macos")]
pub struct AppLoginItem;

#[cfg(target_os = "macos")]
impl LoginItem for AppLoginItem {
    fn is_enabled(&self) -> bool {
        use objc2_service_management::{SMAppService, SMAppServiceStatus};
        let service = unsafe { SMAppService::mainAppService() };
        (unsafe { service.status() }) == SMAppServiceStatus::Enabled
    }

    fn register(&self) -> std::io::Result<()> {
        use objc2_service_management::SMAppService;
        let service = unsafe { SMAppService::mainAppService() };
        unsafe { service.registerAndReturnError() }
            .map_err(|e| std::io::Error::other(e.to_string()))
    }

    fn unregister(&self) -> std::io::Result<()> {
        use objc2_service_management::SMAppService;
        let service = unsafe { SMAppService::mainAppService() };
        unsafe { service.unregisterAndReturnError() }
            .map_err(|e| std::io::Error::other(e.to_string()))
    }
}

/// Linux XDG autostart: `~/.config/autostart/gameunite.desktop`. The executable is `$APPIMAGE`
/// when GameUnite runs from an AppImage (the mounted path changes on every start).
pub struct XdgAutostart {
    dir: std::path::PathBuf,
    exe: std::path::PathBuf,
}

impl XdgAutostart {
    pub fn new(dir: impl Into<std::path::PathBuf>, exe: impl Into<std::path::PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            exe: exe.into(),
        }
    }

    pub fn file(&self) -> std::path::PathBuf {
        self.dir.join("gameunite.desktop")
    }

    /// The `$APPIMAGE` path when there is one, else the current executable.
    pub fn exe_from(
        appimage: Option<std::ffi::OsString>,
        current: Option<std::path::PathBuf>,
    ) -> Option<std::path::PathBuf> {
        appimage
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from)
            .or(current)
    }

    pub fn for_current_exe() -> Option<Self> {
        let exe = Self::exe_from(std::env::var_os("APPIMAGE"), std::env::current_exe().ok())?;
        Some(Self::new(dirs::config_dir()?.join("autostart"), exe))
    }

    fn entry(&self) -> String {
        let exe = self.exe.display();
        let exe = if exe.to_string().contains(' ') {
            format!("\"{exe}\"")
        } else {
            exe.to_string()
        };
        format!(
            "[Desktop Entry]\nType=Application\nName=GameUnite\nExec={exe} --hidden\nX-GNOME-Autostart-enabled=true\n"
        )
    }
}

impl LoginItem for XdgAutostart {
    fn is_enabled(&self) -> bool {
        self.file().is_file()
    }

    fn register(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.file(), self.entry())
    }

    fn unregister(&self) -> std::io::Result<()> {
        match std::fs::remove_file(self.file()) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::Path;

    #[derive(Default)]
    struct MemKey(RefCell<Option<String>>);

    impl RunKey for MemKey {
        fn get(&self) -> Option<String> {
            self.0.borrow().clone()
        }
        fn set(&self, command: &str) -> std::io::Result<()> {
            *self.0.borrow_mut() = Some(command.to_string());
            Ok(())
        }
        fn remove(&self) -> std::io::Result<()> {
            *self.0.borrow_mut() = None;
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeLogin(RefCell<bool>);

    impl LoginItem for FakeLogin {
        fn is_enabled(&self) -> bool {
            *self.0.borrow()
        }
        fn register(&self) -> std::io::Result<()> {
            *self.0.borrow_mut() = true;
            Ok(())
        }
        fn unregister(&self) -> std::io::Result<()> {
            *self.0.borrow_mut() = false;
            Ok(())
        }
    }

    #[test]
    fn follows_the_login_item_setting() {
        let item = FakeLogin::default();
        assert!(sync_login(&item, true).unwrap());
        assert!(item.is_enabled());
        assert!(!sync_login(&item, true).unwrap(), "already on");
        assert!(sync_login(&item, false).unwrap());
        assert!(!item.is_enabled());
        assert!(!sync_login(&item, false).unwrap());
    }

    #[test]
    fn xdg_autostart_follows_the_setting() {
        let tmp = tempfile::tempdir().unwrap();
        let item = XdgAutostart::new(tmp.path(), "/opt/GameUnite.AppImage");
        assert!(!item.is_enabled());
        assert!(sync_login(&item, true).unwrap());
        let text = std::fs::read_to_string(item.file()).unwrap();
        assert!(text.contains("[Desktop Entry]"));
        assert!(text.contains("Type=Application"));
        assert!(text.contains("Name=GameUnite"));
        assert!(text.contains("Exec=/opt/GameUnite.AppImage --hidden"));
        assert!(text.contains("X-GNOME-Autostart-enabled=true"));
        assert!(item.is_enabled());
        assert!(!sync_login(&item, true).unwrap(), "already there");
        assert!(sync_login(&item, false).unwrap());
        assert!(!item.is_enabled());
        assert!(!sync_login(&item, false).unwrap());
    }

    #[test]
    fn the_appimage_path_wins_over_the_mounted_executable() {
        let appimage = Some(std::ffi::OsString::from(
            "/home/u/Applications/GameUnite.AppImage",
        ));
        let mounted = Some(std::path::PathBuf::from(
            "/tmp/.mount_GameUn/usr/bin/gameunite",
        ));
        assert_eq!(
            XdgAutostart::exe_from(appimage, mounted),
            Some(std::path::PathBuf::from(
                "/home/u/Applications/GameUnite.AppImage"
            ))
        );
        assert_eq!(
            XdgAutostart::exe_from(None, Some(std::path::PathBuf::from("/usr/bin/gameunite"))),
            Some(std::path::PathBuf::from("/usr/bin/gameunite"))
        );
        assert_eq!(XdgAutostart::exe_from(None, None), None);
    }

    #[test]
    fn follows_the_setting_and_the_executable() {
        let key = MemKey::default();
        let exe = Path::new(r"C:\Apps\GameUnite\gameunite.exe");
        assert!(sync(&key, true, exe).unwrap());
        assert_eq!(
            key.get().as_deref(),
            Some(r#""C:\Apps\GameUnite\gameunite.exe""#)
        );
        assert!(!sync(&key, true, exe).unwrap(), "already there");
        let moved = Path::new(r"D:\GameUnite\gameunite.exe");
        assert!(sync(&key, true, moved).unwrap(), "rewritten after a move");
        assert!(
            !sync(&key, false, exe).unwrap(),
            "another executable's entry is left alone"
        );
        assert!(sync(&key, false, moved).unwrap());
        assert_eq!(key.get(), None);
        assert!(!sync(&key, false, moved).unwrap());
    }
}
