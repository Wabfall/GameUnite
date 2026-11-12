//! Header sniffing: which system a file's content belongs to (spec 5.2, step 3).

use std::path::Path;

/// The system id a file's content gives away, or `None`.
pub fn sniff(_path: &Path) -> Option<&'static str> {
    None
}
