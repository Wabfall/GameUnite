//! Files found in ROM folders that are never games (spec 5.2).

const EXTENSIONS: &[&str] = &[
    ".txt",
    ".nfo",
    ".sfv",
    ".md5",
    ".sha1",
    ".diz",
    ".url",
    ".htm",
    ".html",
    ".pdf",
    ".jpg",
    ".jpeg",
    ".png",
    ".gif",
    ".bmp",
    ".webp",
    ".mp4",
    ".mkv",
    ".exe",
    ".msi",
    ".dll",
    ".bat",
    ".ps1",
    ".db",
    ".ini",
    ".xml",
    ".json",
    ".log",
    ".srm",
    ".sav",
    ".state",
    ".torrent",
    ".part",
    ".!qb",
];

pub fn is_debris(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    lower == "thumbs.db" || lower == "desktop.ini" || EXTENSIONS.iter().any(|e| lower.ends_with(e))
}
