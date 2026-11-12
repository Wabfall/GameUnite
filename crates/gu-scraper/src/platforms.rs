//! ES-DE platform → ScreenScraper system id, LaunchBox platforms, libretro thumbnail folders.
//! The ScreenScraper ids are checked by hand against `systemesListe.php` (jalon-4.md).

pub struct Platform {
    pub id: &'static str,
    /// 0: none.
    pub screenscraper: u32,
    pub launchbox: &'static [&'static str],
    pub libretro: &'static [&'static str],
}

const fn p(
    id: &'static str,
    screenscraper: u32,
    launchbox: &'static [&'static str],
    libretro: &'static [&'static str],
) -> Platform {
    Platform {
        id,
        screenscraper,
        launchbox,
        libretro,
    }
}

const MAME: &[&str] = &["MAME", "FBNeo - Arcade Games"];
const ARCADE: &[&str] = &["Arcade"];
const NES: &[&str] = &["Nintendo - Nintendo Entertainment System"];
const SNES: &[&str] = &["Nintendo - Super Nintendo Entertainment System"];
const MD: &[&str] = &["Sega - Mega Drive - Genesis"];
const MCD: &[&str] = &["Sega - Mega-CD - Sega CD"];
const PCE: &[&str] = &["NEC - PC Engine - TurboGrafx 16"];
const PCECD: &[&str] = &["NEC - PC Engine CD - TurboGrafx-CD"];

pub const PLATFORMS: &[Platform] = &[
    p("arcade", 75, ARCADE, MAME),
    p("mame", 75, ARCADE, MAME),
    p("fbneo", 75, ARCADE, &["FBNeo - Arcade Games", "MAME"]),
    p("cps1", 6, ARCADE, MAME),
    p("cps2", 7, ARCADE, MAME),
    p("cps3", 8, ARCADE, MAME),
    p(
        "neogeo",
        142,
        &["SNK Neo Geo AES", "Arcade"],
        &["SNK - Neo Geo", "MAME", "FBNeo - Arcade Games"],
    ),
    p("naomi", 56, &["Sega Naomi"], &["Sega - Naomi"]),
    p("nes", 3, &["Nintendo Entertainment System"], NES),
    p("famicom", 3, &["Nintendo Entertainment System"], NES),
    p(
        "fds",
        106,
        &["Nintendo Famicom Disk System"],
        &["Nintendo - Family Computer Disk System"],
    ),
    p("snes", 4, &["Super Nintendo Entertainment System"], SNES),
    p("sfc", 4, &["Super Nintendo Entertainment System"], SNES),
    p(
        "satellaview",
        107,
        &["Nintendo Satellaview"],
        &["Nintendo - Satellaview"],
    ),
    p("n64", 14, &["Nintendo 64"], &["Nintendo - Nintendo 64"]),
    p("gc", 13, &["Nintendo GameCube"], &["Nintendo - GameCube"]),
    p("wii", 16, &["Nintendo Wii"], &["Nintendo - Wii"]),
    p("wiiu", 18, &["Nintendo Wii U"], &["Nintendo - Wii U"]),
    p("switch", 225, &["Nintendo Switch"], &[]),
    p("gb", 9, &["Nintendo Game Boy"], &["Nintendo - Game Boy"]),
    p(
        "gbc",
        10,
        &["Nintendo Game Boy Color"],
        &["Nintendo - Game Boy Color"],
    ),
    p(
        "gba",
        12,
        &["Nintendo Game Boy Advance"],
        &["Nintendo - Game Boy Advance"],
    ),
    p("nds", 15, &["Nintendo DS"], &["Nintendo - Nintendo DS"]),
    p("n3ds", 17, &["Nintendo 3DS"], &["Nintendo - Nintendo 3DS"]),
    p(
        "virtualboy",
        11,
        &["Nintendo Virtual Boy"],
        &["Nintendo - Virtual Boy"],
    ),
    p(
        "pokemini",
        211,
        &["Nintendo Pokemon Mini"],
        &["Nintendo - Pokemon Mini"],
    ),
    p(
        "mastersystem",
        2,
        &["Sega Master System"],
        &["Sega - Master System - Mark III"],
    ),
    p("megadrive", 1, &["Sega Genesis"], MD),
    p("genesis", 1, &["Sega Genesis"], MD),
    p("sega32x", 19, &["Sega 32X"], &["Sega - 32X"]),
    p("segacd", 20, &["Sega CD"], MCD),
    p("megacd", 20, &["Sega CD"], MCD),
    p("gamegear", 21, &["Sega Game Gear"], &["Sega - Game Gear"]),
    p("sg-1000", 109, &["Sega SG-1000"], &["Sega - SG-1000"]),
    p("saturn", 22, &["Sega Saturn"], &["Sega - Saturn"]),
    p("dreamcast", 23, &["Sega Dreamcast"], &["Sega - Dreamcast"]),
    p("psx", 57, &["Sony Playstation"], &["Sony - PlayStation"]),
    p(
        "ps2",
        58,
        &["Sony Playstation 2"],
        &["Sony - PlayStation 2"],
    ),
    p(
        "ps3",
        59,
        &["Sony Playstation 3"],
        &["Sony - PlayStation 3"],
    ),
    p("ps4", 60, &["Sony Playstation 4"], &[]),
    p("psp", 61, &["Sony PSP"], &["Sony - PlayStation Portable"]),
    p(
        "psvita",
        62,
        &["Sony Playstation Vita"],
        &["Sony - PlayStation Vita"],
    ),
    p("pcengine", 31, &["NEC TurboGrafx-16"], PCE),
    p("tg16", 31, &["NEC TurboGrafx-16"], PCE),
    p("pcenginecd", 114, &["NEC TurboGrafx-CD"], PCECD),
    p("tg-cd", 114, &["NEC TurboGrafx-CD"], PCECD),
    p(
        "supergrafx",
        105,
        &["PC Engine SuperGrafx"],
        &["NEC - PC Engine SuperGrafx"],
    ),
    p("neogeocd", 70, &["SNK Neo Geo CD"], &["SNK - Neo Geo CD"]),
    p(
        "ngp",
        25,
        &["SNK Neo Geo Pocket"],
        &["SNK - Neo Geo Pocket"],
    ),
    p(
        "ngpc",
        82,
        &["SNK Neo Geo Pocket Color"],
        &["SNK - Neo Geo Pocket Color"],
    ),
    p("wonderswan", 45, &["WonderSwan"], &["Bandai - WonderSwan"]),
    p(
        "wonderswancolor",
        46,
        &["WonderSwan Color"],
        &["Bandai - WonderSwan Color"],
    ),
    p("atari2600", 26, &["Atari 2600"], &["Atari - 2600"]),
    p("atari5200", 40, &["Atari 5200"], &["Atari - 5200"]),
    p("atari7800", 41, &["Atari 7800"], &["Atari - 7800"]),
    p("atarilynx", 28, &["Atari Lynx"], &["Atari - Lynx"]),
    p("atarijaguar", 27, &["Atari Jaguar"], &["Atari - Jaguar"]),
    p(
        "colecovision",
        48,
        &["ColecoVision"],
        &["Coleco - ColecoVision"],
    ),
    p(
        "3do",
        29,
        &["3DO Interactive Multiplayer"],
        &["The 3DO Company - 3DO"],
    ),
    p("xbox", 32, &["Microsoft Xbox"], &["Microsoft - Xbox"]),
    p(
        "xbox360",
        33,
        &["Microsoft Xbox 360"],
        &["Microsoft - Xbox 360"],
    ),
    p("msx", 113, &["Microsoft MSX"], &["Microsoft - MSX"]),
    p("c64", 66, &["Commodore 64"], &["Commodore - 64"]),
    p("amiga", 64, &["Commodore Amiga"], &["Commodore - Amiga"]),
    p("amstradcpc", 65, &["Amstrad CPC"], &["Amstrad - CPC"]),
    p("pc", 135, &["MS-DOS"], &["DOS"]),
    p("windows", 138, &["Windows"], &[]),
    p("pcgames", 138, &["Windows"], &[]),
];

/// The system id first (`pcgames` is not ES-DE's DOS `pc`), then its platform ids.
pub fn find(system: &str, platforms: &[String]) -> Option<&'static Platform> {
    std::iter::once(system)
        .chain(platforms.iter().map(String::as_str))
        .find_map(|id| PLATFORMS.iter().find(|p| p.id == id))
}

/// Games named by MAME short names (`1942.zip`).
pub fn is_arcade(p: &Platform) -> bool {
    p.launchbox.contains(&"Arcade")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_system_then_platform() {
        assert_eq!(find("snesna", &["snes".into()]).unwrap().screenscraper, 4);
        assert_eq!(
            find("pcgames", &["pc".into()]).unwrap().launchbox,
            &["Windows"]
        );
        assert_eq!(find("pc", &["pc".into()]).unwrap().libretro, &["DOS"]);
        assert!(find("nope", &[]).is_none());
        assert!(is_arcade(find("cps2", &[]).unwrap()));
        let mut ids: Vec<&str> = PLATFORMS.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PLATFORMS.len(), "no duplicate ids");
    }
}
