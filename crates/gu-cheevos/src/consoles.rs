//! ES-DE system ids → RetroAchievements console ids (and the rcheevos `RC_CONSOLE_*` value,
//! which is the same number).

/// `(ES-DE system, console id, name in API_GetConsoleIDs)`. Names are checked by a test
/// against the saved API answer: fix the table, not the fixture, when they differ.
pub const TABLE: &[(&str, u32, &str)] = &[
    ("megadrive", 1, "Genesis/Mega Drive"),
    ("genesis", 1, "Genesis/Mega Drive"),
    ("n64", 2, "Nintendo 64"),
    ("snes", 3, "SNES/Super Famicom"),
    ("sfc", 3, "SNES/Super Famicom"),
    ("gb", 4, "Game Boy"),
    ("gba", 5, "Game Boy Advance"),
    ("gbc", 6, "Game Boy Color"),
    ("nes", 7, "NES/Famicom"),
    ("famicom", 7, "NES/Famicom"),
    ("pcengine", 8, "PC Engine/TurboGrafx-16"),
    ("tg16", 8, "PC Engine/TurboGrafx-16"),
    ("segacd", 9, "Sega CD"),
    ("megacd", 9, "Sega CD"),
    ("sega32x", 10, "32X"),
    ("mastersystem", 11, "Master System"),
    ("psx", 12, "PlayStation"),
    ("atarilynx", 13, "Atari Lynx"),
    ("ngp", 14, "Neo Geo Pocket"),
    ("ngpc", 14, "Neo Geo Pocket"),
    ("gamegear", 15, "Game Gear"),
    ("gc", 16, "GameCube"),
    ("atarijaguar", 17, "Atari Jaguar"),
    ("nds", 18, "Nintendo DS"),
    ("wii", 19, "Wii"),
    ("ps2", 21, "PlayStation 2"),
    ("atari2600", 25, "Atari 2600"),
    ("arcade", 27, "Arcade"),
    ("virtualboy", 28, "Virtual Boy"),
    ("saturn", 39, "Saturn"),
    ("dreamcast", 40, "Dreamcast"),
    ("psp", 41, "PlayStation Portable"),
    ("3do", 43, "3DO Interactive Multiplayer"),
    ("colecovision", 44, "ColecoVision"),
    ("intellivision", 45, "Intellivision"),
    ("vectrex", 46, "Vectrex"),
    ("atari7800", 51, "Atari 7800"),
    ("wonderswan", 53, "WonderSwan"),
    ("wonderswancolor", 53, "WonderSwan"),
    ("neogeocd", 56, "Neo Geo CD"),
    ("pcenginecd", 76, "PC Engine CD/TurboGrafx-CD"),
];

pub fn console_of(system: &str) -> Option<u32> {
    TABLE
        .iter()
        .find(|(s, _, _)| *s == system)
        .map(|(_, id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_systems() {
        assert_eq!(console_of("snes"), Some(3));
        assert_eq!(console_of("psx"), Some(12));
        assert_eq!(console_of("ps2"), Some(21));
        assert_eq!(console_of("gc"), Some(16));
        assert_eq!(console_of("nds"), Some(18));
        assert_eq!(console_of("switch"), None);
    }

    #[test]
    fn names_match_the_api() {
        let api: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../tests/fixtures/console_ids.json")).unwrap();
        for (system, id, name) in TABLE {
            let entry = api
                .iter()
                .find(|c| c["ID"] == *id)
                .unwrap_or_else(|| panic!("{system}: id {id} unknown"));
            assert_eq!(entry["Name"].as_str().unwrap(), *name, "{system}");
        }
    }
}
