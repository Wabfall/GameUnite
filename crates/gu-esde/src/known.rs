//! Manufacturer, year and short name of common ES-DE systems.

use crate::systems::SystemDef;
use gu_core::SystemInfo;
use std::path::PathBuf;

pub struct KnownSystem {
    pub name: &'static str,
    pub manufacturer: &'static str,
    pub year: Option<u16>,
}

const fn k(name: &'static str, manufacturer: &'static str, year: u16) -> KnownSystem {
    KnownSystem {
        name,
        manufacturer,
        year: Some(year),
    }
}

pub fn known(id: &str) -> Option<KnownSystem> {
    Some(match id {
        "nes" => k("NES", "Nintendo", 1983),
        "snes" => k("Super Nintendo", "Nintendo", 1990),
        "n64" => k("Nintendo 64", "Nintendo", 1996),
        "gc" => k("GameCube", "Nintendo", 2001),
        "wii" => k("Wii", "Nintendo", 2006),
        "wiiu" => k("Wii U", "Nintendo", 2012),
        "switch" => k("Switch", "Nintendo", 2017),
        "gb" => k("Game Boy", "Nintendo", 1989),
        "gbc" => k("Game Boy Color", "Nintendo", 1998),
        "gba" => k("Game Boy Advance", "Nintendo", 2001),
        "nds" => k("Nintendo DS", "Nintendo", 2004),
        "n3ds" => k("Nintendo 3DS", "Nintendo", 2011),
        "mastersystem" => k("Master System", "Sega", 1985),
        "megadrive" | "genesis" => k("Mega Drive", "Sega", 1988),
        "segacd" => k("Mega-CD", "Sega", 1991),
        "sega32x" => k("32X", "Sega", 1994),
        "saturn" => k("Saturn", "Sega", 1994),
        "dreamcast" => k("Dreamcast", "Sega", 1998),
        "gamegear" => k("Game Gear", "Sega", 1990),
        "psx" => k("PlayStation", "Sony", 1994),
        "ps2" => k("PlayStation 2", "Sony", 2000),
        "ps3" => k("PlayStation 3", "Sony", 2006),
        "ps4" => k("PlayStation 4", "Sony", 2013),
        "psp" => k("PSP", "Sony", 2004),
        "psvita" => k("PS Vita", "Sony", 2011),
        "xbox" => k("Xbox", "Microsoft", 2001),
        "xbox360" => k("Xbox 360", "Microsoft", 2005),
        "atari2600" => k("Atari 2600", "Atari", 1977),
        "atari7800" => k("Atari 7800", "Atari", 1986),
        "pcengine" => k("PC Engine", "NEC", 1987),
        "pcenginecd" => k("PC Engine CD", "NEC", 1988),
        "neogeo" => k("Neo Geo", "SNK", 1990),
        "arcade" | "mame" | "fbneo" => KnownSystem {
            name: "Arcade",
            manufacturer: "Arcade",
            year: None,
        },
        "windows" => KnownSystem {
            name: "Windows",
            manufacturer: "PC",
            year: None,
        },
        _ => return None,
    })
}

pub fn system_info(def: &SystemDef, rom_dir: PathBuf, sort_order: i64) -> SystemInfo {
    let known = known(&def.name);
    SystemInfo {
        id: def.name.clone(),
        name: known
            .as_ref()
            .map_or_else(|| def.full_name.clone(), |k| k.name.to_string()),
        full_name: def.full_name.clone(),
        manufacturer: known.as_ref().map(|k| k.manufacturer.to_string()),
        year: known.as_ref().and_then(|k| k.year),
        rom_dir,
        extensions: def.extensions.clone(),
        platform_ids: def.platforms.clone(),
        sort_order,
        hidden: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::SystemDef;
    use std::path::PathBuf;

    fn def(name: &str) -> SystemDef {
        SystemDef {
            name: name.into(),
            full_name: format!("Full {name}"),
            path: String::new(),
            extensions: vec![".zip".into()],
            commands: vec![],
            platforms: vec![name.into()],
        }
    }

    #[test]
    fn known_system_gets_manufacturer_year_and_short_name() {
        let info = system_info(&def("snes"), PathBuf::from(r"D:\roms\snes"), 3);
        assert_eq!(info.name, "Super Nintendo");
        assert_eq!(info.manufacturer.as_deref(), Some("Nintendo"));
        assert_eq!(info.year, Some(1990));
        assert_eq!(info.sort_order, 3);
    }

    #[test]
    fn unknown_system_falls_back_to_full_name() {
        let info = system_info(&def("zzz"), PathBuf::new(), 0);
        assert_eq!(info.name, "Full zzz");
        assert_eq!(info.manufacturer, None);
    }
}
