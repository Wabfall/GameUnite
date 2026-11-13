//! HTTP byte ranges for video playback, and media types.

use std::path::Path;

/// Largest answer to an open-ended range (`bytes=0-`): the player asks for the rest later.
pub const MAX_CHUNK: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteRange {
    Full,
    /// Inclusive bounds.
    Partial(u64, u64),
    Unsatisfiable,
}

/// One range of a `Range` header (`bytes=a-b`, `bytes=a-`, `bytes=-n`); anything else is `Full`.
pub fn parse_range(header: Option<&str>, len: u64) -> ByteRange {
    let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
        return ByteRange::Full;
    };
    let spec = spec.split(',').next().unwrap_or("").trim();
    let Some((a, b)) = spec.split_once('-') else {
        return ByteRange::Full;
    };
    let (a, b) = (a.trim(), b.trim());
    if len == 0 {
        return ByteRange::Unsatisfiable;
    }
    let last = len - 1;
    let (start, end) = match (a.parse::<u64>().ok(), b.parse::<u64>().ok()) {
        (Some(s), Some(e)) => (s, e.min(last)),
        (Some(s), None) if b.is_empty() => (s, last.min(s.saturating_add(MAX_CHUNK - 1))),
        (None, Some(n)) if a.is_empty() => (len.saturating_sub(n), last),
        _ => return ByteRange::Full,
    };
    if start > last || start > end {
        ByteRange::Unsatisfiable
    } else {
        ByteRange::Partial(start, end)
    }
}

pub fn mime_for(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn audio_types() {
        assert_eq!(mime_for(Path::new("a.ogg")), "audio/ogg");
        assert_eq!(mime_for(Path::new("a.WAV")), "audio/wav");
        assert_eq!(mime_for(Path::new("a.mp3")), "audio/mpeg");
    }

    #[test]
    fn parses_ranges() {
        assert_eq!(parse_range(None, 1000), ByteRange::Full);
        assert_eq!(
            parse_range(Some("bytes=0-99"), 1000),
            ByteRange::Partial(0, 99)
        );
        assert_eq!(
            parse_range(Some("bytes=900-"), 1000),
            ByteRange::Partial(900, 999)
        );
        assert_eq!(
            parse_range(Some("bytes=-100"), 1000),
            ByteRange::Partial(900, 999)
        );
        assert_eq!(
            parse_range(Some("bytes=0-5000"), 1000),
            ByteRange::Partial(0, 999)
        );
        assert_eq!(
            parse_range(Some("bytes=1000-"), 1000),
            ByteRange::Unsatisfiable
        );
        assert_eq!(parse_range(Some("items=0-1"), 1000), ByteRange::Full);
        assert_eq!(
            parse_range(Some("bytes=5-2"), 1000),
            ByteRange::Unsatisfiable
        );
    }

    #[test]
    fn open_ended_ranges_are_capped() {
        let len = 100 * 1024 * 1024;
        assert_eq!(
            parse_range(Some("bytes=0-"), len),
            ByteRange::Partial(0, MAX_CHUNK - 1)
        );
    }

    #[test]
    fn mime_types() {
        assert_eq!(mime_for(Path::new("a/b.MP4")), "video/mp4");
        assert_eq!(mime_for(Path::new("x.jpeg")), "image/jpeg");
        assert_eq!(mime_for(Path::new("x.webp")), "image/webp");
        assert_eq!(mime_for(Path::new("x.png")), "image/png");
        assert_eq!(mime_for(Path::new("x.pdf")), "application/pdf");
        assert_eq!(mime_for(Path::new("x")), "application/octet-stream");
    }
}
