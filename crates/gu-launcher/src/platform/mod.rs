//! What depends on the operating system.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(unix)]
mod unix;
#[cfg(all(unix, not(target_os = "macos")))]
pub use unix::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::close_windows;
#[cfg(target_os = "macos")]
pub use unix::{process_names, processes, terminate, Job};

#[cfg(not(any(windows, unix)))]
mod other;
#[cfg(not(any(windows, unix)))]
pub use other::*;
