//! The version written in an executable's Windows resources.

use std::path::Path;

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

#[cfg(not(windows))]
pub fn file_version(_exe: &Path) -> Option<String> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn reads_the_version_of_a_system_executable() {
        let v = super::file_version(std::path::Path::new(r"C:\Windows\System32\notepad.exe"));
        assert!(v.is_some_and(|v| v.chars().next().unwrap().is_ascii_digit()));
    }
}
