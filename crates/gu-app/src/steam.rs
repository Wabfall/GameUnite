//! Steam images and store descriptions (spec §5.5): local files first, then GameUnite's cache,
//! then the network; every download is cached so an offline start still has what it saw.

use gu_core::MediaKind;
use gu_http::Http;
use gu_pcgames::steam::{self, SteamDetails};
use gu_pcgames::{PcGame, Store};
use std::path::{Path, PathBuf};

const APP_DETAILS: &str = "https://store.steampowered.com/api/appdetails";

/// Steam's language and country codes for a GameUnite language id; English otherwise.
pub fn language(code: Option<&str>) -> (&'static str, &'static str) {
    match code.unwrap_or("en") {
        "fr" => ("french", "fr"),
        "de" => ("german", "de"),
        "es" => ("spanish", "es"),
        "it" => ("italian", "it"),
        "pt" => ("brazilian", "br"),
        "nl" => ("dutch", "nl"),
        "pl" => ("polish", "pl"),
        "ru" => ("russian", "ru"),
        "uk" => ("ukrainian", "ua"),
        "tr" => ("turkish", "tr"),
        "ja" => ("japanese", "jp"),
        "ko" => ("koreana", "kr"),
        "zh" => ("schinese", "cn"),
        _ => ("english", "us"),
    }
}

fn details_file(cache: &Path, appid: &str, lang: &str) -> PathBuf {
    cache.join(appid).join(format!("appdetails-{lang}.json"))
}

/// `appdetails` from the cache, else from the network (and cached). `None` when neither works.
pub fn details(
    http: Option<&dyn Http>,
    cache: &Path,
    appid: &str,
    code: Option<&str>,
) -> Option<SteamDetails> {
    let (lang, cc) = language(code);
    let file = details_file(cache, appid, lang);
    if let Ok(body) = std::fs::read(&file) {
        if let Some(d) = steam::parse_appdetails(&body, appid) {
            return Some(d);
        }
    }
    let http = http?;
    let url = format!("{APP_DETAILS}?appids={appid}&l={lang}&cc={cc}");
    let r = http.get(&url).ok()?;
    if r.status != 200 {
        return None;
    }
    let d = steam::parse_appdetails(&r.body, appid)?;
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&file, &r.body);
    Some(d)
}

/// Local Steam files, then cached downloads, then the CDN for the missing kinds.
/// A failed download stops the CDN attempts for the rest of the import (offline start).
pub fn images(
    http: Option<&dyn Http>,
    cache: &Path,
    appid: &str,
    local: Vec<(MediaKind, PathBuf)>,
) -> Vec<(MediaKind, PathBuf)> {
    let mut out = steam::merge_images(local, steam::cached_images(cache, appid));
    let Some(http) = http else {
        return out;
    };
    for (file, kind) in steam::IMAGE_FILES {
        if out.iter().any(|(k, _)| *k == kind) {
            continue;
        }
        let dir = cache.join(appid);
        if std::fs::create_dir_all(&dir).is_err() {
            break;
        }
        let dest = dir.join(file);
        match http.download(&steam::cdn_image_url(appid, file), &dest) {
            Ok(200) if dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0) => {
                out.push((kind, dest));
            }
            _ => {
                let _ = std::fs::remove_file(&dest);
                break;
            }
        }
    }
    out
}

/// Fills `images` and `meta` of the Steam games, and drops the programs sold on Steam that are
/// not games (Lossless Scaling…); other stores are left alone.
pub fn enrich(games: &mut Vec<PcGame>, http: Option<&dyn Http>, cache: &Path, code: Option<&str>) {
    let mut network = http.is_some();
    let mut software: Vec<String> = Vec::new();
    for game in games.iter_mut().filter(|g| g.store == Store::Steam) {
        let local = std::mem::take(&mut game.images);
        game.images = images(network.then_some(http).flatten(), cache, &game.id, local);
        if game.meta.is_some() {
            continue;
        }
        // The cached answer first: an offline start must not lose the description.
        if let Some(d) = details(None, cache, &game.id, code) {
            if d.software {
                software.push(game.id.clone());
            }
            game.meta = Some(d.into_meta(&game.name));
            continue;
        }
        if !network {
            continue;
        }
        match details(http, cache, &game.id, code) {
            Some(d) => {
                if d.software {
                    software.push(game.id.clone());
                }
                game.meta = Some(d.into_meta(&game.name));
            }
            None => network = false,
        }
    }
    games.retain(|g| g.store != Store::Steam || !software.contains(&g.id));
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gu_http::FakeHttp;

    fn details_body(appid: &str) -> String {
        format!(
            r#"{{"{appid}":{{"success":true,"data":{{
                "name":"Hades","short_description":"<p>Sortez des Enfers.</p>",
                "developers":["Supergiant Games"],"publishers":["Supergiant Games"],
                "genres":[{{"description":"Action"}}],"release_date":{{"date":"17 Sep, 2020"}}}}}}}}"#
        )
    }

    #[test]
    fn languages_map_to_steam_codes_with_english_for_the_rest() {
        assert_eq!(language(Some("ja")), ("japanese", "jp"));
        assert_eq!(language(Some("pt")), ("brazilian", "br"));
        assert_eq!(language(Some("xx")), ("english", "us"));
        assert_eq!(language(None), ("english", "us"));
    }

    /// The interface's languages (`ui/src/lib/i18n/languages.ts`), English first.
    pub(crate) fn ui_languages() -> Vec<String> {
        let ts = include_str!("../../../ui/src/lib/i18n/languages.ts");
        let ids: Vec<String> = ts
            .split("id: \"")
            .skip(1)
            .map(|s| s[..s.find('"').unwrap()].to_string())
            .collect();
        assert!(ids.len() >= 14 && ids[0] == "en", "{ids:?}");
        ids
    }

    #[test]
    fn every_interface_language_has_its_steam_language() {
        for id in ui_languages().iter().filter(|id| *id != "en") {
            assert_ne!(
                language(Some(id)).0,
                "english",
                "{id}: map it in steam::language"
            );
        }
    }

    #[test]
    fn a_program_sold_on_steam_is_not_a_game() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        let body = |id: &str, name: &str, genres: &str| {
            format!(
                r#"{{"{id}":{{"success":true,"data":{{"type":"game","name":"{name}","genres":[{genres}]}}}}}}"#
            )
        };
        let utility = r#"{"id":"57","description":"Utilitaires"}"#;
        let casual = r#"{"id":"4","description":"Occasionnel"}"#;
        http.on("appids=1&", 200, body("1", "Lossless Scaling", utility));
        // Both a pastime and a tool, by its maker's own choice: it stays.
        let both = format!("{casual},{utility}");
        http.on("appids=2&", 200, body("2", "Wallpaper Engine", &both));
        http.on("appids=3&", 200, body("3", "No genre", ""));
        let steam_game = |id: &str| PcGame {
            store: Store::Steam,
            id: id.into(),
            name: id.into(),
            install_dir: None,
            launch_uri: String::new(),
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        };
        let ids = |http: Option<&dyn Http>| {
            let mut games: Vec<PcGame> = ["1", "2", "3"].map(steam_game).into();
            enrich(&mut games, http, tmp.path(), Some("fr"));
            games.into_iter().map(|g| g.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(Some(&http)), ["2", "3"]);
        assert_eq!(ids(None), ["2", "3"], "from the cache, offline");
    }

    #[test]
    fn appdetails_are_cached_then_reused_offline() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("appdetails", 200, details_body("1145360"));
        let d = details(Some(&http), tmp.path(), "1145360", Some("fr")).unwrap();
        assert_eq!(d.description.as_deref(), Some("Sortez des Enfers."));
        assert!(http.calls()[0].contains("l=french"));
        assert!(http.calls()[0].contains("cc=fr"));
        let cached = details(None, tmp.path(), "1145360", Some("fr")).unwrap();
        assert_eq!(cached.description.as_deref(), Some("Sortez des Enfers."));
    }

    #[test]
    fn images_keep_local_files_and_download_the_missing_kinds() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("library_hero.jpg", 200, b"hero");
        http.on("logo.png", 200, b"logo");
        let local = vec![(MediaKind::Cover, PathBuf::from("D:/Steam/cover.jpg"))];
        let out = images(Some(&http), tmp.path(), "42", local);
        assert_eq!(
            out[0],
            (MediaKind::Cover, PathBuf::from("D:/Steam/cover.jpg"))
        );
        assert!(out.iter().any(|(k, _)| *k == MediaKind::Fanart));
        assert!(out.iter().any(|(k, _)| *k == MediaKind::Marquee));
        assert_eq!(http.calls().len(), 2, "the cover is not downloaded again");
        // Offline: the cache is enough.
        let again = images(None, tmp.path(), "42", Vec::new());
        assert_eq!(again.len(), 2);
    }

    #[test]
    fn a_failed_image_stops_the_cdn_for_the_import() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        let mut games = vec![
            PcGame {
                store: Store::Steam,
                id: "1".into(),
                name: "One".into(),
                install_dir: None,
                launch_uri: "steam://rungameid/1".into(),
                install_uri: None,
                installed: true,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            },
            PcGame {
                store: Store::Steam,
                id: "2".into(),
                name: "Two".into(),
                install_dir: None,
                launch_uri: "steam://rungameid/2".into(),
                install_uri: None,
                installed: true,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            },
        ];
        enrich(&mut games, Some(&http), tmp.path(), None);
        assert!(
            http.calls().len() <= 2,
            "one failed request is enough to stop: {:?}",
            http.calls()
        );
    }
}
