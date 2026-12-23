//! Files of a ROM folder that are not games: updates and DLC (installed in the emulator, never
//! started), console system files, loose data, and the parts of a disc image whose sheet
//! (`.cue`, `.gdi`, `.ccd`, `.mds`) is the game. The rules read names, sizes and first bytes
//! only, so they are the same on Windows, macOS, Linux and Android.

use crate::scan::RomFile;
use gu_core::title::{clean, stem, tags, words};
use gu_core::{Loc, Storage};
use std::collections::{BTreeMap, HashSet};

/// Consoles whose games come with separate update and DLC files.
const WITH_UPDATES: &[&str] = &[
    "switch", "n3ds", "new3ds", "wiiu", "wii", "ps3", "ps4", "ps5", "psvita", "psp", "xbox",
    "xbox360", "xboxone",
];

/// Consoles whose `.bin` is a disc image, not a cartridge.
const DISC_SYSTEMS: &[&str] = &[
    "psx",
    "ps2",
    "saturn",
    "saturnjp",
    "segacd",
    "megacd",
    "megacdjp",
    "dreamcast",
    "pcenginecd",
    "tg-cd",
    "neogeocd",
    "neogeocdjp",
    "3do",
    "pcfx",
    "cdimono1",
    "amigacd32",
];

/// BIOS sets of arcade boards: they sit next to the games because the games need them.
const ARCADE_BIOS: &[&str] = &[
    "neogeo",
    "neocdz",
    "pgm",
    "qsound",
    "qsound_hle",
    "skns",
    "stvbios",
    "decocass",
    "naomi",
    "naomi2",
    "naomigd",
    "awbios",
    "hikaru",
    "f355bios",
    "f355dlx",
    "airlbios",
    "hod2bios",
    "konamigx",
    "megaplay",
    "megatech",
    "playch10",
    "nss",
    "cvs",
    "isgsm",
    "midssio",
    "hng64",
    "acpsx",
    "atpsx",
    "cpzn1",
    "cpzn2",
    "taitofx1",
    "taitogn",
    "tps",
    "tourvis",
    "bubsys",
    "crysbios",
    "sys573",
    "sys246",
    "sys256",
    "chihiro",
    "triforce",
    "namcoc69",
    "namcoc70",
    "namcoc75",
    "ym2608",
    "coh1000c",
    "coh1000t",
    "coh1000w",
    "coh1002e",
    "coh1002m",
    "coh3002c",
];

const ARCADE: &[&str] = &[
    "arcade",
    "neogeo",
    "mame",
    "mame-advmame",
    "fbneo",
    "fba",
    "cps",
    "cps1",
    "cps2",
    "cps3",
    "naomi",
    "naomi2",
    "naomigd",
    "atomiswave",
    "model2",
    "model3",
    "stv",
    "consolearcade",
];

/// Exact names of system files the emulators ask for, whatever the console's folder.
const SYSTEM_FILES: &[&str] = &[
    "bios7",
    "bios9",
    "biosnds7",
    "biosnds9",
    "gba_bios",
    "gb_bios",
    "gbc_bios",
    "sgb_bios",
    "dc_boot",
    "dc_flash",
    "dc_nvmem",
    "sega_101",
    "mpr-17933",
    "saturn_bios",
    "syscard1",
    "syscard2",
    "syscard3",
    "gexpress",
    "disksys",
    "lynxboot",
    "rom0",
    "rom1",
    "rom2",
    "erom",
    "panafz1",
    "panafz10",
    "goldstar",
    "boot9",
    "boot11",
    "aes_keys",
    "bios_cd_e",
    "bios_cd_j",
    "bios_cd_u",
    "mcpx_1.0",
];

/// A BIOS or a firmware is small; a game whose title has the word is not.
const BIOS_MAX: u64 = 16 * 1024 * 1024;

/// Folders kept next to the games for what is not one. Never descended into.
pub fn is_side_folder(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "_hidden" | "bios" | "_bios" | "firmware" | "dlc" | "dlcs" | "update" | "updates"
    )
}

/// The 64-bit title id in a file name (`[0100152000022800]`, `(0100ECD018EBE000)`).
fn title_ids(stem: &str) -> Vec<u64> {
    tags(stem)
        .into_iter()
        .filter(|t| t.len() == 16)
        .filter_map(|t| u64::from_str_radix(t, 16).ok())
        .collect()
}

/// `Some(true)` for an update or a DLC, `Some(false)` for a base game, by title id.
fn add_on_by_id(system: &str, stem: &str) -> Option<bool> {
    let kinds: Vec<bool> = title_ids(stem)
        .into_iter()
        .filter_map(|id| match system {
            // The last 13 bits: zero for the game, 0x800 for its update; DLC start at 0x1000.
            "switch" if id >> 56 == 0x01 => Some(id & 0x1fff != 0),
            // The category, in the upper half: 0E is an update, 8C (3DS) or 0C (Wii U) a DLC.
            "n3ds" | "new3ds" if id >> 48 == 0x0004 => {
                Some(matches!((id >> 32) as u32 & 0xffff, 0x000e | 0x008c))
            }
            "wiiu" if id >> 48 == 0x0005 => {
                Some(matches!((id >> 32) as u32 & 0xffff, 0x000e | 0x000c))
            }
            _ => None,
        })
        .collect();
    (!kinds.is_empty()).then(|| kinds.iter().all(|add_on| *add_on))
}

/// An update or a DLC of a game, told by its title id, else by its name.
pub fn is_add_on(system: &str, path: &str) -> bool {
    if !WITH_UPDATES.contains(&system) {
        return false;
    }
    let name = stem(path);
    if let Some(add_on) = add_on_by_id(system, name) {
        return add_on;
    }
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    // A cartridge dump is a game, sometimes with its updates merged in.
    if matches!(ext.as_str(), "xci" | "xcz" | "3ds" | "cci") {
        return false;
    }
    let marker = |w: &str| {
        matches!(
            w,
            "dlc" | "dlcs" | "upd" | "update" | "updates" | "patch" | "addon"
        )
    };
    let tagged = tags(name).into_iter().any(|t| {
        let w = words(t);
        w.first().is_some_and(|f| marker(f))
            && !w.iter().skip(1).any(|x| {
                marker(x) || matches!(x.as_str(), "base" | "game" | "incl" | "included" | "merged")
            })
    });
    if tagged {
        return true;
    }
    let title = words(&clean(name));
    // `Donkey Kong Country Tropical Freeze Update`, `Game Update v1.2.0`.
    let ends = |w: &[String]| w.len() > 1 && w.last().is_some_and(|l| marker(l));
    let version = title.iter().rposition(|w| {
        !(w.strip_prefix('v').unwrap_or(w))
            .bytes()
            .all(|b| b.is_ascii_digit())
            || w == "v"
    });
    if version.is_some_and(|last| ends(&title[..=last])) {
        return true;
    }
    // Switch updates carry their version, a multiple of 65536: `[v131072]`, `…_v262144`.
    system == "switch"
        && (tags(name).into_iter().map(str::to_string))
            .chain(title.last().cloned())
            .filter_map(|t| t.to_lowercase().strip_prefix('v')?.parse::<u64>().ok())
            .any(|v| v > 0 && v % 65_536 == 0)
}

/// A console's own system file (BIOS, firmware), told by its name and its size.
pub fn is_system_file(system: &str, path: &str, size: u64) -> bool {
    let name = stem(path).to_lowercase();
    if ARCADE.contains(&system) && ARCADE_BIOS.contains(&name.as_str()) {
        return true;
    }
    if tags(&name).contains(&"bios") {
        return true;
    }
    if size > BIOS_MAX {
        return false;
    }
    let w = words(&name.replace('_', " "));
    let sony = name.starts_with("scph")
        && name["scph".len()..]
            .trim_start_matches(['-', '_', ' '])
            .bytes()
            .take(4)
            .filter(u8::is_ascii_digit)
            .count()
            == 4;
    sony || SYSTEM_FILES.contains(&name.as_str()) || w.iter().any(|x| x == "bios")
}

/// Bytes needed to recognise a disc image.
const DISC_HEAD: usize = 0x9400;

/// A CD or DVD image: raw sectors (their sync pattern), or an ISO 9660 / UDF volume.
fn is_disc_image(head: &[u8]) -> bool {
    const SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];
    let at = |i: usize, what: &[u8]| head.get(i..i + what.len()) == Some(what);
    at(0, &SYNC)
        || [0x8001, 0x9311, 0x9319]
            .iter()
            .any(|i| at(*i, b"CD001") || at(*i, b"BEA01"))
}

/// The title id of a 3DS installer (`.cia`), from the metadata that follows its certificates
/// and its ticket.
fn cia_title(head: &[u8]) -> Option<u64> {
    let size = |at: usize| -> Option<usize> {
        let n = u32::from_le_bytes(head.get(at..at + 4)?.try_into().ok()?) as usize;
        n.checked_next_multiple_of(64)
    };
    let metadata = size(0)?.checked_add(size(8)?)?.checked_add(size(12)?)?;
    let at = metadata.checked_add(0x18C)?;
    let id = head.get(at..at.checked_add(8)?)?;
    Some(u64::from_be_bytes(id.try_into().ok()?))
}

/// Files a sheet names, relative to the system folder.
pub fn sheet_files(text: &str, sheet: &str, gdi: bool) -> Vec<String> {
    let dir = sheet.rsplit_once('/').map(|(d, _)| d);
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            let rest = if gdi {
                // `3 45000 4 2352 "track 03.bin" 0`
                l.splitn(5, char::is_whitespace).nth(4)?
            } else {
                let (word, rest) = l.split_once(char::is_whitespace)?;
                word.eq_ignore_ascii_case("file").then_some(rest)?
            };
            let rest = rest.trim();
            let name = match rest.strip_prefix('"') {
                Some(q) => q.split('"').next()?,
                None => rest.rsplit_once(char::is_whitespace)?.0.trim(),
            };
            let name = name.replace('\\', "/");
            let name = name.trim_start_matches("./");
            Some(match dir {
                Some(d) => format!("{d}/{name}"),
                None => name.to_string(),
            })
        })
        .collect()
}

/// Parts of the disc images of `roms` (lower-case paths): what a sheet names, and the files
/// of the same name next to a sheet that names nothing.
fn disc_parts(storage: &dyn Storage, dir: &Loc, roms: &[RomFile]) -> HashSet<String> {
    let mut parts = HashSet::new();
    for r in roms.iter().filter(|r| !r.is_dir) {
        let lower = r.rel_path.to_lowercase();
        let Some((base, ext)) = lower.rsplit_once('.') else {
            continue;
        };
        let same_name: &[&str] = match ext {
            "cue" | "gdi" => {
                let head = storage
                    .read_head(&dir.join(&r.rel_path), 64 * 1024)
                    .unwrap_or_default();
                let named = sheet_files(&String::from_utf8_lossy(&head), &lower, ext == "gdi");
                parts.extend(named.into_iter().map(|p| p.to_lowercase()));
                &["bin", "img", "ccd"]
            }
            "ccd" => &["img", "sub", "bin"],
            "mds" => &["mdf"],
            "toc" => &["bin"],
            _ => continue,
        };
        parts.extend(same_name.iter().map(|e| format!("{base}.{e}")));
    }
    parts
}

/// Removes what is not a game from the files of one system folder.
pub fn retain_games(storage: &dyn Storage, dir: &Loc, system: &str, roms: &mut Vec<RomFile>) {
    let parts = disc_parts(storage, dir, roms);
    let discs = DISC_SYSTEMS.contains(&system);
    roms.retain(|r| {
        if is_add_on(system, &r.rel_path) {
            return false;
        }
        if r.is_dir {
            return true;
        }
        let lower = r.rel_path.to_lowercase();
        if lower.ends_with(".cia") {
            // An installer holds a game, or an update or DLC of one.
            return storage
                .read_head(&dir.join(&r.rel_path), 0x4000)
                .and_then(|head| cia_title(&head))
                .is_none_or(|id| matches!(id >> 32, 0x0004_0000 | 0x0004_0002));
        }
        if parts.contains(&lower) || is_system_file(system, &r.rel_path, r.size) {
            return false;
        }
        if discs && lower.ends_with(".bin") && r.size > 0 {
            // Unreadable: kept, the emulator will say why.
            return storage
                .read_head(&dir.join(&r.rel_path), DISC_HEAD)
                .is_none_or(|head| is_disc_image(&head));
        }
        true
    });
}

/// Discs of the games on several discs without a playlist, by the path of the first one: the
/// first disc is the game, the player picks another one on its page. A disc 2 without its disc 1
/// stays a game. Copies in another format or another folder stay apart.
pub fn disc_sets(roms: &[RomFile]) -> BTreeMap<String, Vec<String>> {
    let mut sets: BTreeMap<(String, String, String), BTreeMap<u32, String>> = BTreeMap::new();
    for r in roms {
        let Some((base, n)) = gu_core::title::disc(stem(&r.rel_path)) else {
            continue;
        };
        let mut dirs: Vec<&str> = r.rel_path.split('/').collect();
        dirs.pop();
        // `Driver 2 [Disc1]/Driver 2 [Disc1].cue`: one folder per disc.
        let folder = match dirs.last().and_then(|d| gu_core::title::disc(d)) {
            Some((name, m)) if m == n => {
                dirs.pop();
                format!("{}//{name}", dirs.join("/"))
            }
            _ => dirs.join("/"),
        };
        let ext = r.rel_path.rsplit('.').next().unwrap_or("").to_lowercase();
        sets.entry((folder, base, ext))
            .or_default()
            .entry(n)
            .or_insert_with(|| r.rel_path.clone());
    }
    sets.into_values()
        .filter(|s| s.len() > 1 && s.contains_key(&1))
        .map(|s| {
            let discs: Vec<String> = s.into_values().collect();
            (discs[0].clone(), discs)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_core::FsStorage;
    use std::fs;

    #[test]
    fn a_3ds_installer_is_a_game_unless_it_holds_an_update() {
        let tmp = tempfile::tempdir().unwrap();
        let cia = |name: &str, id: u64| {
            let mut b = vec![0u8; 0x4000];
            b[0..4].copy_from_slice(&0x2020u32.to_le_bytes());
            b[8..12].copy_from_slice(&0xA00u32.to_le_bytes());
            b[12..16].copy_from_slice(&0x350u32.to_le_bytes());
            let at = 0x2040 + 0xA00 + 0x380 + 0x18C;
            b[at..at + 8].copy_from_slice(&id.to_be_bytes());
            fs::write(tmp.path().join(name), &b).unwrap();
            RomFile {
                rel_path: name.into(),
                is_dir: false,
                size: b.len() as u64,
            }
        };
        let mut roms = vec![
            cia("Mario Kart 7.cia", 0x0004_0000_0003_0800),
            cia("MK7 1.2.cia", 0x0004_000E_0003_0800),
            cia("MK7 extra.cia", 0x0004_008C_0003_0800),
        ];
        retain_games(&FsStorage, &Loc::from(tmp.path()), "n3ds", &mut roms);
        let left: Vec<&str> = roms.iter().map(|r| r.rel_path.as_str()).collect();
        assert_eq!(left, ["Mario Kart 7.cia"]);
    }

    #[test]
    fn switch_updates_and_dlc_by_title_id() {
        for game in [
            "Animal Crossing New Horizons [01006F8002326000][v0].nsp",
            "Paper Mario The Thousand Year Door [v0] (0100ECD018EBE000).xci",
            "Mario Kart 8 Deluxe.nsp",
            "Fire Emblem Engage [0100A6301214E000][v0][Base].nsp",
            "Super Mario Galaxy 2 (v1.2.0) (EU) SuperXCI-MBC.xci",
            "Zelda [Base + Update + DLC].nsp",
            "Zelda [DLC included].nsp",
            "Pokemon Violet [v0].xci",
        ] {
            assert!(!is_add_on("switch", game), "{game}");
        }
        for extra in [
            "Mario Party Superstars [01006FE013472800][v131072].nsp",
            "Animal Crossing [DLC Nook Inc silk rug] [01006F800232712D][v0].nsp",
            "[DLC] Mario + Rabbids Kingdom Battle - Steampunk Pack.nsp",
            "[UPDATE] Mario + Rabbids Kingdom Battle.nsp",
            "Donkey Kong Country Tropical Freeze Update.nsp",
            "Some Game Update v1.2.0.nsp",
            "v-cadence_of_hyrule_v262144.nsp",
        ] {
            assert!(is_add_on("switch", extra), "{extra}");
        }
    }

    #[test]
    fn other_consoles_and_ordinary_titles() {
        assert!(is_add_on("n3ds", "Mario Kart 7 [0004000E00030800].cia"));
        assert!(!is_add_on("n3ds", "Mario Kart 7 [0004000000030800].cia"));
        assert!(is_add_on("wiiu", "Mario Party 10 [DLC]"));
        assert!(is_add_on("ps3", "Game (Update).pkg"));
        // A game about it, and consoles without separate updates.
        assert!(!is_add_on("xbox360", "DLC Quest.iso"));
        assert!(!is_add_on("snes", "Patch.sfc"));
        assert!(!is_add_on("snes", "Super Game (Update).sfc"));
    }

    #[test]
    fn system_files_are_not_games() {
        let mb = 1024 * 1024;
        for (sys, f, size) in [
            ("ps2", "SCPH-70004_BIOS_V12_PAL_200.BIN", 4 * mb),
            ("ps2", "PS2 Bios 30004R V6 Pal.bin", 4 * mb),
            ("ps2", "scph39001.bin", 4 * mb),
            ("psx", "scph1001.bin", mb / 2),
            ("neogeo", "neogeo.zip", 2 * mb),
            ("gba", "gba_bios.bin", 16 * 1024),
            ("gba", "[BIOS] Game Boy Advance (World).gba", 16 * 1024),
        ] {
            assert!(is_system_file(sys, f, size), "{f}");
        }
        assert!(!is_system_file("ps2", "BioShock.iso", 4000 * mb));
        assert!(!is_system_file("neogeo", "mslug.zip", 20 * mb));
        assert!(!is_system_file("snes", "neogeo.zip", mb));
    }

    #[test]
    fn a_disc_image_is_one_game() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let mut raw = vec![0u8, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];
        raw.resize(4096, 1);
        fs::create_dir_all(d.join("Rayman (USA)")).unwrap();
        fs::write(
            d.join("Rayman (USA)/Rayman (USA).cue"),
            "FILE \"Rayman (USA).bin\" BINARY\r\n  TRACK 01 MODE1/2352\r\n",
        )
        .unwrap();
        fs::write(d.join("Rayman (USA)/Rayman (USA).bin"), &raw).unwrap();
        fs::write(d.join("Lone.bin"), &raw).unwrap();
        fs::write(d.join("data1.bin"), "not a disc").unwrap();
        fs::write(d.join("FF9.ccd"), "[CloneCD]").unwrap();
        fs::write(d.join("FF9.img"), &raw).unwrap();
        fs::write(d.join("Empty.bin"), "").unwrap();
        let exts: Vec<String> = [".cue", ".bin", ".img", ".ccd"].map(String::from).into();
        let none = HashSet::new();
        let dir = Loc::from(d);
        let mut roms = crate::scan::scan_system(&FsStorage, &dir, &exts, &none, &none);
        retain_games(&FsStorage, &dir, "psx", &mut roms);
        let left: Vec<&str> = roms.iter().map(|r| r.rel_path.as_str()).collect();
        assert_eq!(
            left,
            // An empty file stays, so that its page says it must be copied again.
            [
                "Empty.bin",
                "FF9.ccd",
                "Lone.bin",
                "Rayman (USA)/Rayman (USA).cue"
            ]
        );
    }

    #[test]
    fn dreamcast_tracks_belong_to_their_gdi() {
        let gdi = "3\n1 0 4 2352 track01.bin 0\n2 756 0 2352 \"track 02.raw\" 0\n";
        assert_eq!(
            sheet_files(gdi, "Crazy Taxi/disc.gdi", true),
            ["Crazy Taxi/track01.bin", "Crazy Taxi/track 02.raw"]
        );
    }

    #[test]
    fn discs_of_a_game_form_a_set() {
        let f = |p: &str| RomFile {
            rel_path: p.into(),
            is_dir: false,
            size: 1,
        };
        let sets = disc_sets(&[
            f("Driver 2 [Disc1] [SLUS-01161]/Driver 2 [Disc1] [SLUS-01161].cue"),
            f("Driver 2 [Disc2] [SLUS-01318]/Driver 2 [Disc2] [SLUS-01318].cue"),
            f("Lost Odyssey (Disc 1).iso"),
            f("Lost Odyssey (Disc 1).chd"),
            f("Lost Odyssey (Disc 2).iso"),
            f("Orphan (Disc 2).iso"),
        ]);
        assert_eq!(sets.len(), 2);
        assert_eq!(
            sets["Lost Odyssey (Disc 1).iso"],
            ["Lost Odyssey (Disc 1).iso", "Lost Odyssey (Disc 2).iso"]
        );
        assert_eq!(
            sets["Driver 2 [Disc1] [SLUS-01161]/Driver 2 [Disc1] [SLUS-01161].cue"].len(),
            2
        );
    }
}
