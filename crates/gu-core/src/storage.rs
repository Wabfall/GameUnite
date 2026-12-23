//! Where games are read from: a local folder, or a Storage Access Framework tree (spec §7.3).
//!
//! The scanner only knows this trait, so the same code walks `~/ROMs` on a PC and a
//! `content://` tree chosen by the user on Android.

use std::io::Read;
use std::path::{Path, PathBuf};

/// A file or folder: a local path, or a SAF tree plus one document of that tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Loc {
    Path(PathBuf),
    Saf { tree: String, document: String },
}

impl Loc {
    pub fn path(path: impl Into<PathBuf>) -> Self {
        Self::Path(path.into())
    }

    pub fn saf(tree: impl Into<String>, document: impl Into<String>) -> Self {
        Self::Saf {
            tree: tree.into(),
            document: document.into(),
        }
    }

    /// The root document of a `content://…/tree/<id>` URI.
    pub fn tree_root(tree: impl Into<String>) -> Self {
        let tree = tree.into();
        let document = match tree.rsplit_once("/tree/") {
            Some((prefix, id)) => format!("{prefix}/tree/{id}/document/{id}"),
            None => tree.clone(),
        };
        Self::Saf { tree, document }
    }

    pub fn as_path(&self) -> Option<&Path> {
        match self {
            Loc::Path(p) => Some(p),
            Loc::Saf { .. } => None,
        }
    }

    pub fn tree(&self) -> Option<&str> {
        match self {
            Loc::Path(_) => None,
            Loc::Saf { tree, .. } => Some(tree),
        }
    }

    /// The `content://…/document/…` URI of a SAF location.
    pub fn document(&self) -> Option<&str> {
        match self {
            Loc::Path(_) => None,
            Loc::Saf { document, .. } => Some(document),
        }
    }

    /// A readable path: the local path, or the decoded SAF document path.
    pub fn display(&self) -> String {
        match self {
            Loc::Path(p) => p.to_string_lossy().into_owned(),
            Loc::Saf { document, .. } => saf_display(document),
        }
    }

    /// `rel` (with `/` separators) below this location.
    pub fn join(&self, rel: &str) -> Loc {
        match self {
            Loc::Path(p) => Loc::Path(p.join(rel)),
            Loc::Saf { tree, document } => Loc::Saf {
                tree: tree.clone(),
                document: saf_join(document, rel),
            },
        }
    }

    pub fn file_name(&self) -> Option<String> {
        match self {
            Loc::Path(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()),
            Loc::Saf { document, .. } => {
                let id = percent_decode(saf_document_id(document));
                let name = id.rsplit('/').next().unwrap_or(&id).to_string();
                Some(name)
            }
        }
    }

    /// The folder of a file. `None` at the root of a volume.
    pub fn parent(&self) -> Option<Loc> {
        match self {
            Loc::Path(p) => p.parent().map(|d| Loc::Path(d.to_path_buf())),
            Loc::Saf { tree, document } => {
                let (prefix, id) = document.rsplit_once("/document/")?;
                let id = percent_decode(id);
                let (dir, _) = id.rsplit_once('/')?;
                Some(Loc::Saf {
                    tree: tree.clone(),
                    document: format!("{prefix}/document/{}", percent_encode(dir)),
                })
            }
        }
    }

    /// `path` ends with `other` (the relative path of a listed entry).
    pub fn ends_with(&self, other: &str) -> bool {
        match self {
            Loc::Path(p) => p.ends_with(other),
            Loc::Saf { document, .. } => {
                let id = percent_decode(saf_document_id(document));
                let other = other.trim_matches('/');
                id == other || id.ends_with(&format!("/{other}"))
            }
        }
    }
}

impl PartialEq<PathBuf> for Loc {
    fn eq(&self, other: &PathBuf) -> bool {
        matches!(self, Loc::Path(p) if p == other)
    }
}

impl PartialEq<Path> for Loc {
    fn eq(&self, other: &Path) -> bool {
        matches!(self, Loc::Path(p) if p == other)
    }
}

impl From<PathBuf> for Loc {
    fn from(value: PathBuf) -> Self {
        Loc::Path(value)
    }
}

impl From<&Path> for Loc {
    fn from(value: &Path) -> Self {
        Loc::Path(value.to_path_buf())
    }
}

/// One entry of a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Modification time, in seconds since the Unix epoch.
    pub modified: Option<i64>,
    pub loc: Loc,
}

/// How the scanner reads folders: `FsStorage` on desktop, the SAF bridge on Android.
pub trait Storage: Send + Sync {
    fn list(&self, dir: &Loc) -> Vec<Entry>;
    fn read_head(&self, file: &Loc, n: usize) -> Option<Vec<u8>>;
    fn display_path(&self, loc: &Loc) -> String;
    fn file_path(&self, loc: &Loc) -> Option<PathBuf>;

    /// The file itself, to read anywhere in it (a zip's list, a disc image's folders).
    fn open(&self, loc: &Loc) -> Option<std::fs::File> {
        std::fs::File::open(loc.as_path()?).ok()
    }

    /// The file or folder is there.
    fn exists(&self, loc: &Loc) -> bool {
        match loc {
            Loc::Path(p) => p.exists(),
            Loc::Saf { .. } => self.read_head(loc, 1).is_some() || !self.list(loc).is_empty(),
        }
    }
}

/// Local folders and files.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsStorage;

impl Storage for FsStorage {
    fn list(&self, dir: &Loc) -> Vec<Entry> {
        let Some(path) = dir.as_path() else {
            return Vec::new();
        };
        let Ok(read) = std::fs::read_dir(path) else {
            return Vec::new();
        };
        read.flatten()
            .map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let path = e.path();
                let meta = e.metadata().ok();
                Entry {
                    is_dir: meta.as_ref().is_some_and(|m| m.is_dir()),
                    size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                    modified: meta
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64),
                    name,
                    loc: Loc::Path(path),
                }
            })
            .collect()
    }

    fn read_head(&self, file: &Loc, n: usize) -> Option<Vec<u8>> {
        let path = file.as_path()?;
        let mut buf = Vec::new();
        std::fs::File::open(path)
            .ok()?
            .take(n as u64)
            .read_to_end(&mut buf)
            .ok()?;
        Some(buf)
    }

    fn display_path(&self, loc: &Loc) -> String {
        loc.display()
    }

    fn file_path(&self, loc: &Loc) -> Option<PathBuf> {
        loc.as_path().map(Path::to_path_buf)
    }
}

/// One document returned by the Android `listTree` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<i64>,
    /// The `content://…/document/…` URI of this child.
    pub document: String,
}

/// What only the Android plugin can do behind the trait.
pub trait SafBridge: Send + Sync {
    fn list(&self, tree: &str, document: &str) -> Vec<SafEntry>;
    fn read_head(&self, document: &str, n: usize) -> Option<Vec<u8>>;
    /// The local path of a document, when the provider is internal or SD storage.
    fn file_path(&self, document: &str) -> Option<PathBuf>;
    /// The document as a file, when the provider can give one.
    fn open(&self, _document: &str) -> Option<std::fs::File> {
        None
    }
}

/// A SAF tree read through the Android plugin.
pub struct SafeStorage<B: SafBridge> {
    bridge: B,
}

impl<B: SafBridge> SafeStorage<B> {
    pub fn new(bridge: B) -> Self {
        Self { bridge }
    }
}

impl<B: SafBridge> Storage for SafeStorage<B> {
    fn list(&self, dir: &Loc) -> Vec<Entry> {
        let Loc::Saf { tree, document } = dir else {
            // A path root on Android is still read by the filesystem.
            return FsStorage.list(dir);
        };
        self.bridge
            .list(tree, document)
            .into_iter()
            .map(|e| Entry {
                name: e.name,
                is_dir: e.is_dir,
                size: e.size,
                modified: e.modified,
                loc: Loc::Saf {
                    tree: tree.clone(),
                    document: e.document,
                },
            })
            .collect()
    }

    fn read_head(&self, file: &Loc, n: usize) -> Option<Vec<u8>> {
        match file {
            Loc::Path(_) => FsStorage.read_head(file, n),
            Loc::Saf { .. } => self.bridge.read_head(file.document()?, n),
        }
    }

    fn display_path(&self, loc: &Loc) -> String {
        loc.display()
    }

    fn file_path(&self, loc: &Loc) -> Option<PathBuf> {
        match loc {
            Loc::Path(p) => Some(p.clone()),
            Loc::Saf { .. } => self.bridge.file_path(loc.document()?),
        }
    }

    fn open(&self, loc: &Loc) -> Option<std::fs::File> {
        match loc {
            Loc::Path(_) => FsStorage.open(loc),
            Loc::Saf { .. } => self.bridge.open(loc.document()?),
        }
    }
}

fn saf_document_id(uri: &str) -> &str {
    uri.rsplit_once("/document/")
        .map(|(_, id)| id)
        .unwrap_or(uri)
}

fn saf_join(uri: &str, rel: &str) -> String {
    let Some((prefix, id)) = uri.rsplit_once("/document/") else {
        return uri.to_string();
    };
    let id = percent_decode(id);
    let rel = rel.replace('\\', "/");
    let rel = rel.trim_matches('/');
    let joined = if rel.is_empty() {
        id
    } else {
        format!("{}/{}", id.trim_end_matches('/'), rel)
    };
    format!("{prefix}/document/{}", percent_encode(&joined))
}

/// The Android path behind a document, when it names a real volume.
fn saf_display(uri: &str) -> String {
    let id = percent_decode(saf_document_id(uri));
    match id.split_once(':') {
        Some(("primary", rest)) => {
            format!("/storage/emulated/0/{}", rest.trim_start_matches('/'))
        }
        Some((volume, rest)) if !volume.is_empty() => {
            format!("/storage/{volume}/{}", rest.trim_start_matches('/'))
        }
        _ => id,
    }
}

/// `%3A` → `:` in a document URI.
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(a), Some(b)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(a * 16 + b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
    out
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_beside_another_is_found_from_it() {
        let tree = "content://x/tree/primary%3AROMs";
        let dir = Loc::tree_root(tree).join("psx");
        assert_eq!(dir.join("Game (Disc 1).cue").parent(), Some(dir.clone()));
        assert_eq!(
            Loc::path("/roms/psx/a.cue").parent(),
            Some(Loc::path("/roms/psx"))
        );
    }

    #[test]
    fn fs_storage_lists_and_reads_heads() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("snes")).unwrap();
        std::fs::write(tmp.path().join("snes/Mario.sfc"), b"0123456789").unwrap();
        let root = Loc::from(tmp.path());
        let entries = FsStorage.list(&root);
        let snes = entries.iter().find(|e| e.name == "snes").unwrap();
        assert!(snes.is_dir);
        let rom = snes.loc.join("Mario.sfc");
        assert_eq!(
            FsStorage.read_head(&rom, 4).as_deref(),
            Some(b"0123".as_slice())
        );
        assert_eq!(
            FsStorage.file_path(&rom),
            Some(rom.as_path().unwrap().to_path_buf())
        );
        assert!(!FsStorage.display_path(&rom).is_empty());
    }

    #[test]
    fn saf_paths_are_storage_paths_and_join_encodes() {
        let tree = "content://com.android.externalstorage.documents/tree/primary%3AROMs";
        let doc = "content://com.android.externalstorage.documents/tree/primary%3AROMs/document/primary%3AROMs";
        let root = Loc::saf(tree, doc);
        assert_eq!(root.display(), "/storage/emulated/0/ROMs");
        let child = root.join("snes/Mario Kart.sfc");
        assert_eq!(
            child.document(),
            Some(
                "content://com.android.externalstorage.documents/tree/primary%3AROMs/document/primary%3AROMs%2Fsnes%2FMario%20Kart.sfc"
            )
        );
        assert_eq!(
            child.display(),
            "/storage/emulated/0/ROMs/snes/Mario Kart.sfc"
        );
        assert_eq!(child.file_name().as_deref(), Some("Mario Kart.sfc"));
        assert_eq!(FsStorage.file_path(&child), None);
    }
}
