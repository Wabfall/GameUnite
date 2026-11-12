//! ES-DE platform → ScreenScraper system id, LaunchBox platforms, libretro thumbnail folders.
//! The ids come from GameUnite's system catalog (`gu-systems`), which is checked by a test.

use std::sync::LazyLock;

pub struct Platform {
    pub id: &'static str,
    /// 0: none.
    pub screenscraper: u32,
    pub launchbox: &'static [&'static str],
    pub libretro: &'static [&'static str],
}

fn names(v: &'static [String]) -> &'static [&'static str] {
    Box::leak(
        v.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    )
}

/// Every catalog system with a scraper id, then GameUnite's own PC store system.
pub static PLATFORMS: LazyLock<Vec<Platform>> = LazyLock::new(|| {
    let mut out: Vec<Platform> = gu_systems::catalog()
        .systems
        .iter()
        .filter(|s| {
            s.ids.screenscraper.unwrap_or(0) > 0
                || !s.ids.launchbox.is_empty()
                || !s.ids.libretro.is_empty()
        })
        .map(|s| Platform {
            id: s.id.as_str(),
            screenscraper: s.ids.screenscraper.unwrap_or(0),
            launchbox: names(&s.ids.launchbox),
            libretro: names(&s.ids.libretro),
        })
        .collect();
    // `pcgames` is not an ES-DE system: it is GameUnite's id for PC store games.
    out.push(Platform {
        id: "pcgames",
        screenscraper: 138,
        launchbox: &["Windows"],
        libretro: &[],
    });
    out
});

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
        assert!(is_arcade(find("neogeo", &[]).unwrap()));
        assert!(!is_arcade(find("snes", &[]).unwrap()));
        let mut ids: Vec<&str> = PLATFORMS.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PLATFORMS.len(), "no duplicate ids");
    }
}
