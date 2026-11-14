//! Android: the core's log lines also go to logcat (tag `GameUnite`), so that `adb logcat` shows
//! them on a release build, whose files folder is private.

use std::ffi::CString;
use std::io::Write;
use std::os::raw::{c_char, c_int};

#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

/// `ANDROID_LOG_INFO`.
const INFO: c_int = 4;

/// One log event: `tracing_subscriber::fmt` writes it, then drops the writer.
#[derive(Default)]
pub struct Line(Vec<u8>);

impl Write for Line {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let text: Vec<u8> = self.0.iter().copied().filter(|b| *b != 0).collect();
        let (Ok(tag), Ok(text)) = (CString::new("GameUnite"), CString::new(text)) else {
            return;
        };
        // SAFETY: two valid NUL-terminated strings, read by liblog during the call only.
        unsafe {
            __android_log_write(INFO, tag.as_ptr(), text.as_ptr());
        }
    }
}
