//! Discs left in another console's folder: a PSP game in `psx`, a PlayStation 2 one in `saturn`.
//! The content says which console a disc is for, so the game is listed there; the file itself
//! never moves. Answers are cached, as opening every image at each scan would be slow.

use gu_core::Loc;
use gu_esde::scan::RomFile;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Systems that read the same discs: a game in one of them is where it belongs.
const FAMILIES: &[&[&str]] = &[
    &["psx"],
    &["ps2"],
    &["ps3"],
    &["psp"],
    &["saturn", "saturnjp"],
    &["segacd", "megacd", "megacdjp"],
    &["dreamcast"],
    &["gc"],
    &["wii"],
];

/// Other consoles with discs: none of the signatures above can be one of theirs.
const OTHER_DISCS: &[&str] = &[
    "3do",
    "pcfx",
    "pcenginecd",
    "tg-cd",
    "neogeocd",
    "neogeocdjp",
    "amigacd32",
    "xbox",
    "xbox360",
];

/// What a disc is stored in, whatever its console.
const IMAGES: &[&str] = &[
    "iso", "chd", "bin", "img", "cue", "ccd", "mds", "m3u", "pbp", "rvz", "wia", "gcm",
];

const READERS: usize = 4;

pub fn family(system: &str) -> Option<&'static [&'static str]> {
    FAMILIES.iter().copied().find(|f| f.contains(&system))
}

/// Consoles whose folder is checked. Arcade boards, custom systems and collections of the
/// player keep what they hold.
fn checked(system: &str) -> bool {
    family(system).is_some() || OTHER_DISCS.contains(&system)
}

fn is_image(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    IMAGES.contains(&ext.as_str())
}

/// Consoles already read from the images, by path; a file whose size changed is read again.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct DiscCache {
    #[serde(skip)]
    file: Option<PathBuf>,
    #[serde(skip)]
    changed: bool,
    discs: HashMap<String, (u64, Option<String>)>,
}

impl DiscCache {
    pub fn load(file: &Path) -> Self {
        let mut cache: Self = std::fs::read(file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        cache.file = Some(file.to_path_buf());
        cache
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(file) = self.file.as_ref().filter(|_| self.changed) else {
            return Ok(());
        };
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(file, serde_json::to_vec(self)?)
    }
}

/// The games of `roms` (the folder `dir` of `system`) whose disc is another console's: path →
/// the systems that play it.
pub fn find(
    storage: &dyn gu_core::Storage,
    cache: &mut DiscCache,
    system: &str,
    dir: &Loc,
    roms: &[RomFile],
) -> HashMap<String, &'static [&'static str]> {
    if !checked(system) {
        return HashMap::new();
    }
    let images: Vec<(&RomFile, Loc, String)> = roms
        .iter()
        .filter(|r| !r.is_dir && r.size > 0 && is_image(&r.rel_path))
        .map(|r| {
            let loc = dir.join(&r.rel_path);
            let key = storage.display_path(&loc);
            (r, loc, key)
        })
        .collect();
    let unread: Vec<&(&RomFile, Loc, String)> = images
        .iter()
        .filter(|(r, _, key)| cache.discs.get(key).is_none_or(|(size, _)| *size != r.size))
        .collect();
    let answers = Mutex::new(Vec::with_capacity(unread.len()));
    std::thread::scope(|scope| {
        for part in unread.chunks(unread.len().div_ceil(READERS).max(1)) {
            let answers = &answers;
            scope.spawn(move || {
                for (rom, loc, key) in part {
                    let found = gu_systems::sniff::sniff_loc(storage, loc).map(str::to_string);
                    let mut all = answers.lock().unwrap_or_else(|e| e.into_inner());
                    all.push((key.clone(), (rom.size, found)));
                }
            });
        }
    });
    let answers = answers.into_inner().unwrap_or_else(|e| e.into_inner());
    cache.changed |= !answers.is_empty();
    cache.discs.extend(answers);
    images
        .iter()
        .filter_map(|(rom, _, key)| {
            let found = cache.discs.get(key)?.1.as_deref()?;
            let family = family(found)?;
            (!family.contains(&system)).then(|| (rom.rel_path.clone(), family))
        })
        .collect()
}
