//! The version of an installed emulator, where each system keeps it: the executable's resources
//! (Windows), the bundle's `Info.plist` (macOS), the Flatpak's metadata or the AppImage's name
//! (Linux).

use std::path::{Path, PathBuf};

/// File version of an executable (`a.b.c.d`, trailing `.0` parts removed). Emulators that
/// ship no version resource give `None`; the interface then shows the file date.
#[cfg(windows)]
pub fn file_version(exe: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };

    let wide: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
    let file = PCWSTR(wide.as_ptr());
    let sub = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let query = |block: &[u8], path: &str| -> Option<(*mut core::ffi::c_void, u32)> {
        let mut buffer: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len: u32 = 0;
        let path = sub(path);
        let ok = unsafe {
            VerQueryValueW(
                block.as_ptr() as *const core::ffi::c_void,
                PCWSTR(path.as_ptr()),
                &mut buffer,
                &mut len,
            )
        };
        (ok.as_bool() && !buffer.is_null()).then_some((buffer, len))
    };

    unsafe {
        let size = GetFileVersionInfoSizeW(file, None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(
            file,
            None,
            size,
            block.as_mut_ptr() as *mut core::ffi::c_void,
        )
        .ok()?;

        if let Some((info, _)) = query(&block, "\\") {
            let fixed = &*(info as *const VS_FIXEDFILEINFO);
            if fixed.dwSignature == 0xFEEF04BD
                && (fixed.dwFileVersionMS != 0 || fixed.dwFileVersionLS != 0)
            {
                let parts = [
                    fixed.dwFileVersionMS >> 16,
                    fixed.dwFileVersionMS & 0xFFFF,
                    fixed.dwFileVersionLS >> 16,
                    fixed.dwFileVersionLS & 0xFFFF,
                ];
                return Some(format_parts(&parts));
            }
        }

        // Fixed version 0.0.0.0: the string table, through the first translation.
        let (translation, len) = query(&block, "\\VarFileInfo\\Translation")?;
        if len < 4 {
            return None;
        }
        let lang = *(translation as *const u16);
        let codepage = *(translation as *const u16).add(1);
        let key = format!("\\StringFileInfo\\{lang:04x}{codepage:04x}\\ProductVersion");
        let (text, chars) = query(&block, &key)?;
        let slice = std::slice::from_raw_parts(text as *const u16, chars as usize);
        let version = String::from_utf16_lossy(slice);
        let version = version.trim_matches('\0').trim();
        (!version.is_empty()).then(|| version.to_string())
    }
}

#[cfg(windows)]
fn format_parts(parts: &[u32; 4]) -> String {
    let mut out: Vec<String> = parts.iter().map(|p| p.to_string()).collect();
    while out.len() > 1 && out.last().is_some_and(|p| p == "0") {
        out.pop();
    }
    out.join(".")
}

#[cfg(target_os = "macos")]
pub fn file_version(exe: &Path) -> Option<String> {
    bundle_version(exe)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn file_version(exe: &Path) -> Option<String> {
    flatpak_version(exe).or_else(|| version_in_name(exe))
}

/// `v2.8.2` -> `2.8.2`; what holds no number (`nightly`) is no version.
fn clean(text: &str) -> Option<String> {
    let t = text.trim();
    let t = t.strip_prefix(['v', 'V']).unwrap_or(t);
    t.contains(|c: char| c.is_ascii_digit())
        .then(|| t.to_string())
}

/// `CFBundleShortVersionString` of the `.app` that is, or holds, this executable.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn bundle_version(exe: &Path) -> Option<String> {
    let app = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))?;
    let info = plist::Value::from_file(app.join("Contents").join("Info.plist")).ok()?;
    clean(
        info.as_dictionary()?
            .get("CFBundleShortVersionString")?
            .as_string()?,
    )
}

/// `<root>/exports/bin/<id>`: the newest release of `<root>/app/<id>/…/<id>.metainfo.xml`.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn flatpak_version(exe: &Path) -> Option<String> {
    let id = exe.file_name()?.to_str()?;
    let bin = exe.parent()?;
    let exports = bin.parent()?;
    if !bin.ends_with("bin") || !exports.ends_with("exports") {
        return None;
    }
    let share = exports
        .parent()?
        .join("app")
        .join(id)
        .join("current/active/files/share");
    let files: [PathBuf; 2] = [
        share.join("metainfo").join(format!("{id}.metainfo.xml")),
        share.join("appdata").join(format!("{id}.appdata.xml")),
    ];
    let xml = files.iter().find_map(|f| std::fs::read_to_string(f).ok())?;
    // Releases are written newest first.
    let release = xml.split("<release ").nth(1)?.split('>').next()?;
    let quoted = release.split("version=").nth(1)?;
    let quote = quoted.chars().next().filter(|c| "\"'".contains(*c))?;
    clean(quoted[1..].split(quote).next()?)
}

/// `pcsx2-v2.8.2-linux-appimage-x64-Qt.AppImage` -> `2.8.2`: the first numbers joined by dots.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn version_in_name(exe: &Path) -> Option<String> {
    let name = exe.file_name()?.to_str()?;
    let stem = name
        .strip_suffix(".AppImage")
        .or_else(|| name.strip_suffix(".appimage"))?;
    stem.split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|part| part.trim_matches('.'))
        .find(|part| part.contains('.'))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn reads_the_version_of_a_system_executable() {
        let v = file_version(Path::new(r"C:\Windows\System32\notepad.exe"));
        assert!(v.is_some_and(|v| v.chars().next().unwrap().is_ascii_digit()));
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn a_mac_app_says_its_version_in_its_info_plist() {
        let d = tempfile::tempdir().unwrap();
        let app = d.path().join("PCSX2-v2.8.2.app");
        write(
            &app.join("Contents/Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>v2.8.2</string>
</dict></plist>"#,
        );
        let v = Some("2.8.2".to_string());
        assert_eq!(bundle_version(&app), v);
        assert_eq!(bundle_version(&app.join("Contents/MacOS/PCSX2")), v);
        assert_eq!(bundle_version(&d.path().join("pcsx2")), None);
    }

    #[test]
    fn a_flatpak_says_its_version_in_its_metadata() {
        let d = tempfile::tempdir().unwrap();
        let id = "net.pcsx2.PCSX2";
        write(
            &d.path().join(format!(
                "app/{id}/current/active/files/share/metainfo/{id}.metainfo.xml"
            )),
            r#"<component><releases>
<release version="v2.8.2" date="2026-09-01"/>
<release version="v2.8.1" date="2026-08-01"/>
</releases></component>"#,
        );
        let exe = d.path().join("exports/bin").join(id);
        assert_eq!(flatpak_version(&exe).as_deref(), Some("2.8.2"));
        assert_eq!(flatpak_version(&d.path().join("bin").join(id)), None);
    }

    #[test]
    fn an_appimage_says_its_version_in_its_name() {
        let v = |name: &str| version_in_name(&Path::new("/home/u/Applications").join(name));
        assert_eq!(
            v("pcsx2-v2.8.2-linux-appimage-x64-Qt.AppImage").as_deref(),
            Some("2.8.2")
        );
        assert_eq!(
            v("rpcs3-v0.0.43-20581-fd027c99_linux64.AppImage").as_deref(),
            Some("0.0.43")
        );
        assert_eq!(v("RetroArch-Linux-x86_64.AppImage"), None);
        assert_eq!(v("pcsx2-qt"), None);
    }
}
