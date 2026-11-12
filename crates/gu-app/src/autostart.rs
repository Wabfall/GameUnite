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
