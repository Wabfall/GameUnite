//! ScreenScraper (`api2/jeuInfos.php`): sums, size and file name; every field and media
//! kind. The daily quota comes with each answer.

use crate::http::{enc, Http};
use crate::{
    platforms, url_ext, Found, Identity, Lookup, MatchedBy, MediaRef, Prefs, ScrapedFields, Source,
};
use gu_core::MediaKind;
use serde_json::Value;
use std::sync::Arc;

const API: &str = "https://api.screenscraper.fr/api2/jeuInfos.php";
/// Requests kept for the images of a game: below this, the source answers "quota".
pub const MARGIN: u32 = 15;

/// ScreenScraper media types for each kind, best first.
const MEDIA: [(MediaKind, &[&str]); 11] = [
    (MediaKind::Cover, &["box-2D"]),
    (MediaKind::Back, &["box-2D-back"]),
    (MediaKind::Fanart, &["fanart"]),
    (MediaKind::Screenshot, &["ss"]),
    (MediaKind::Titlescreen, &["sstitle"]),
    (MediaKind::Marquee, &["wheel-hd", "wheel"]),
    (MediaKind::Box3d, &["box-3D"]),
    (MediaKind::Physical, &["support-2D"]),
    (MediaKind::Video, &["video-normalized", "video"]),
    (MediaKind::Manual, &["manuel"]),
    (MediaKind::Miximage, &["mixrbv2", "mixrbv1"]),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    pub id: String,
    pub password: String,
}

pub struct ScreenScraper {
    http: Arc<dyn Http>,
    dev: Credentials,
    user: Option<Credentials>,
    quota: Option<(u32, u32)>,
}

impl ScreenScraper {
    pub fn new(http: Arc<dyn Http>, dev: Credentials, user: Option<Credentials>) -> Self {
        Self {
            http,
            dev,
            user,
            quota: None,
        }
    }

    fn url(&self, system: u32, g: &Identity) -> String {
        let mut q: Vec<(&str, String)> = vec![
            ("devid", self.dev.id.clone()),
            ("devpassword", self.dev.password.clone()),
            (
                "softname",
                format!("GameUnite {}", env!("CARGO_PKG_VERSION")),
            ),
            ("output", "json".into()),
            ("systemeid", system.to_string()),
            ("romtype", "rom".into()),
            (
                "romnom",
                g.inner_name.clone().unwrap_or_else(|| g.file_name.clone()),
            ),
        ];
        if let Some(u) = &self.user {
            q.push(("ssid", u.id.clone()));
            q.push(("sspassword", u.password.clone()));
        }
        if let Some(s) = g.size {
            q.push(("romtaille", s.to_string()));
        }
        for (k, v) in [("crc", &g.crc32), ("md5", &g.md5), ("sha1", &g.sha1)] {
            if let Some(v) = v {
                q.push((k, v.clone()));
            }
        }
        let query: Vec<String> = q.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect();
        format!("{API}?{}", query.join("&"))
    }
}

fn num(v: &Value) -> Option<u32> {
    v.as_u64()
        .map(|n| n as u32)
        .or_else(|| v.as_str()?.trim().parse().ok())
}

fn text(v: &Value) -> Option<String> {
    v["text"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Text of the item whose `key` (`region`, `langue`) comes first in `prefs`, then a
/// worldwide one, then the first.
fn pick<'a>(list: &'a Value, key: &str, prefs: &[String]) -> Option<&'a str> {
    let items = list.as_array()?;
    let rank = |i: &Value| {
        let code = i[key].as_str().unwrap_or("wor");
        prefs
            .iter()
            .position(|p| p == code)
            .unwrap_or(if code == "wor" || code == "ss" {
                prefs.len()
            } else {
                prefs.len() + 1
            })
    };
    items
        .iter()
        .filter(|i| i["text"].as_str().is_some_and(|t| !t.trim().is_empty()))
        .min_by_key(|i| rank(i))
        .and_then(|i| i["text"].as_str())
}

/// `1`, `1-4`, `2+` → (min, max).
pub fn players(s: &str) -> Option<(u8, u8)> {
    let nums: Vec<u8> = s
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect();
    match nums.as_slice() {
        [] | [0] => None,
        [n] => Some((1, *n)),
        [a, b, ..] => Some(((*a).min(*b).max(1), (*a).max(*b))),
    }
}

/// `1994`, `1994-07`, `1994-07-28` → `YYYY-MM-DD`.
pub fn date(s: &str) -> Option<String> {
    let s = s.trim();
    let ok = |d: &str| d.chars().all(|c| c.is_ascii_digit() || c == '-');
    match s.len() {
        4 if ok(s) => Some(format!("{s}-01-01")),
        7 if ok(s) => Some(format!("{s}-01")),
        10 if ok(s) => Some(s.to_string()),
        _ => None,
    }
}

/// ESRB letters → minimum age.
pub fn esrb_age(s: &str) -> Option<u8> {
    let s = s.trim().to_uppercase();
    [
        ("EC", 3),
        ("E10", 10),
        ("E", 6),
        ("T", 13),
        ("M", 17),
        ("AO", 18),
    ]
    .iter()
    .find(|(k, _)| s.starts_with(k))
    .map(|(_, a)| *a)
}

fn age(list: &Value) -> Option<u8> {
    let items = list.as_array()?;
    let of = |t: &str| {
        items
            .iter()
            .find(|i| i["type"].as_str() == Some(t))
            .and_then(|i| i["text"].as_str())
    };
    of("PEGI")
        .and_then(|p| p.trim().parse().ok())
        .or_else(|| of("ESRB").and_then(esrb_age))
}

fn genres(list: &Value, langs: &[String]) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for g in list.as_array()? {
        if let Some(n) = pick(&g["noms"], "langue", langs) {
            let n = n.trim().to_string();
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    (!out.is_empty()).then(|| out.into_iter().take(3).collect::<Vec<_>>().join(" / "))
}

fn media(list: &Value, ty: &str, regions: &[String]) -> Option<(String, String)> {
    let items = list.as_array()?;
    let rank = |i: &Value| {
        let code = i["region"].as_str().unwrap_or("wor");
        regions
            .iter()
            .position(|p| p == code)
            .unwrap_or(if code == "wor" || code == "ss" {
                regions.len()
            } else {
                regions.len() + 1
            })
    };
    items
        .iter()
        .filter(|i| i["type"].as_str() == Some(ty) && i["url"].as_str().is_some())
        .min_by_key(|i| rank(i))
        .map(|i| {
            let url = i["url"].as_str().unwrap_or_default().to_string();
            let ext = i["format"]
                .as_str()
                .map(str::to_lowercase)
                .unwrap_or_else(|| url_ext(&url));
            (url, ext)
        })
}

/// The `jeu` object of an answer.
pub fn parse_game(jeu: &Value, g: &Identity, prefs: &Prefs) -> Found {
    let fields = ScrapedFields {
        name: pick(&jeu["noms"], "region", &prefs.regions).map(|s| s.trim().to_string()),
        description: pick(&jeu["synopsis"], "langue", &prefs.languages)
            .map(|s| s.trim().to_string()),
        release_date: pick(&jeu["dates"], "region", &prefs.regions).and_then(date),
        developer: text(&jeu["developpeur"]),
        publisher: text(&jeu["editeur"]),
        genre: genres(&jeu["genres"], &prefs.languages),
        players: jeu["joueurs"]["text"].as_str().and_then(players),
        rating: jeu["note"]["text"]
            .as_str()
            .and_then(|n| n.trim().parse::<f32>().ok())
            .map(|n| (n / 20.0).clamp(0.0, 1.0)),
        age_rating: age(&jeu["classifications"]),
    };
    let media = MEDIA
        .iter()
        .filter_map(|(kind, types)| {
            types
                .iter()
                .find_map(|t| media(&jeu["medias"], t, &prefs.regions))
                .map(|(url, ext)| MediaRef {
                    kind: *kind,
                    url,
                    ext,
                })
        })
        .collect();
    let rom = &jeu["rom"];
    let same = |key: &str, ours: &Option<String>| matches!((rom[key].as_str(), ours), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b));
    let matched_by =
        if same("romcrc", &g.crc32) || same("rommd5", &g.md5) || same("romsha1", &g.sha1) {
            MatchedBy::Checksum
        } else {
            MatchedBy::Name
        };
    Found {
        fields,
        media,
        matched_by,
    }
}

impl Source for ScreenScraper {
    fn id(&self) -> &'static str {
        "screenscraper"
    }

    fn quota(&self) -> Option<(u32, u32)> {
        self.quota
    }

    fn lookup(&mut self, g: &Identity, prefs: &Prefs) -> Lookup {
        let Some(p) = platforms::find(&g.system, &g.platforms).filter(|p| p.screenscraper > 0)
        else {
            return Lookup::Unsupported;
        };
        if let Some((used, max)) = self.quota {
            if used + MARGIN >= max {
                return Lookup::Quota { until: None };
            }
        }
        let r = match self.http.get(&self.url(p.screenscraper, g)) {
            Ok(r) => r,
            Err(e) => return Lookup::Unavailable(format!("ScreenScraper: {e}")),
        };
        match r.status {
            200 => {}
            404 => return Lookup::NotFound,
            430 => return Lookup::Quota { until: None },
            401 | 403 => {
                return Lookup::Unavailable("ScreenScraper refused the credentials".into())
            }
            423 => return Lookup::Unavailable("ScreenScraper API closed".into()),
            429 => return Lookup::Unavailable("ScreenScraper: too many requests at once".into()),
            s => return Lookup::Unavailable(format!("ScreenScraper HTTP {s}")),
        }
        let Ok(v) = serde_json::from_slice::<Value>(&r.body) else {
            let t = String::from_utf8_lossy(&r.body).to_string();
            return if t.to_lowercase().contains("non trouv") {
                Lookup::NotFound
            } else {
                Lookup::Unavailable(format!(
                    "ScreenScraper: {}",
                    t.chars().take(120).collect::<String>()
                ))
            };
        };
        let resp = &v["response"];
        if let (Some(used), Some(max)) = (
            num(&resp["ssuser"]["requeststoday"]),
            num(&resp["ssuser"]["maxrequestsperday"]),
        ) {
            self.quota = Some((used, max));
        }
        if !resp["jeu"].is_object() {
            return Lookup::NotFound;
        }
        Lookup::Found(Box::new(parse_game(&resp["jeu"], g, prefs)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::FakeHttp;

    const JSON: &str = include_str!("../tests/fixtures/ss-jeuinfos.json");

    fn game() -> Identity {
        Identity {
            system: "snes".into(),
            platforms: vec!["snes".into()],
            file_name: "Super Metroid.zip".into(),
            stem: "Super Metroid".into(),
            name: "Super Metroid".into(),
            size: Some(5),
            crc32: Some("3610A686".into()),
            md5: Some("5d41402abc4b2a76b9719d911017c592".into()),
            inner_name: Some("Super Metroid (Europe) (En,Fr,De).sfc".into()),
            ..Identity::default()
        }
    }

    fn source(http: &Arc<FakeHttp>, user: bool) -> ScreenScraper {
        ScreenScraper::new(
            http.clone(),
            Credentials {
                id: "dev".into(),
                password: "devpw".into(),
            },
            user.then(|| Credentials {
                id: "me".into(),
                password: "secret pw".into(),
            }),
        )
    }

    #[test]
    fn asks_by_sums_and_reads_everything() {
        let http = Arc::new(FakeHttp::new());
        http.on("jeuInfos.php", 200, JSON);
        let mut ss = source(&http, true);
        let Lookup::Found(f) = ss.lookup(&game(), &Prefs::default()) else {
            panic!()
        };
        let url = &http.calls()[0];
        for part in [
            "systemeid=4",
            "crc=3610A686",
            "md5=5d41402abc4b2a76b9719d911017c592",
            "romtaille=5",
            "romnom=Super%20Metroid%20%28Europe%29%20%28En%2CFr%2CDe%29.sfc",
            "ssid=me",
            "sspassword=secret%20pw",
            "output=json",
        ] {
            assert!(url.contains(part), "{part} in {url}");
        }
        assert_eq!(f.matched_by, MatchedBy::Checksum);
        let x = &f.fields;
        assert_eq!(x.name.as_deref(), Some("Super Metroid (FR)"));
        assert_eq!(
            x.description.as_deref(),
            Some("Le dernier Metroid est captif.")
        );
        assert_eq!(
            x.release_date.as_deref(),
            Some("1994-07-28"),
            "no French date: Europe"
        );
        assert_eq!(x.developer.as_deref(), Some("Nintendo R&D1"));
        assert_eq!(x.publisher.as_deref(), Some("Nintendo"));
        assert_eq!(x.genre.as_deref(), Some("Action / Plates-formes"));
        assert_eq!(x.players, Some((1, 1)));
        assert_eq!(x.rating, Some(0.9));
        assert_eq!(x.age_rating, Some(7), "PEGI first");
        let kinds: Vec<MediaKind> = f.media.iter().map(|m| m.kind).collect();
        assert_eq!(
            kinds,
            vec![
                MediaKind::Cover,
                MediaKind::Screenshot,
                MediaKind::Marquee,
                MediaKind::Video,
                MediaKind::Manual
            ]
        );
        assert!(f.media[0].url.ends_with("box-2D(eu)"), "Europe before USA");
        assert_eq!(
            (
                f.media[1].ext.as_str(),
                f.media[3].ext.as_str(),
                f.media[4].ext.as_str()
            ),
            ("jpg", "mp4", "pdf")
        );
        assert_eq!(ss.quota(), Some((120, 20_000)));
    }

    #[test]
    fn answers_without_a_game() {
        let http = Arc::new(FakeHttp::new());
        let mut ss = source(&http, false);
        http.on(
            "jeuInfos.php",
            404,
            "Erreur : Rom/Iso/Dossier non trouvée !",
        );
        assert_eq!(ss.lookup(&game(), &Prefs::default()), Lookup::NotFound);
        assert!(!http.calls()[0].contains("ssid="), "no user account");
        http.on("jeuInfos.php", 430, "Votre quota de scrape est dépassé");
        assert_eq!(
            ss.lookup(&game(), &Prefs::default()),
            Lookup::Quota { until: None }
        );
        http.on("jeuInfos.php", 403, "");
        assert!(matches!(
            ss.lookup(&game(), &Prefs::default()),
            Lookup::Unavailable(_)
        ));
        http.on(
            "jeuInfos.php",
            200,
            "Erreur de login : Vérifier vos identifiants développeur !",
        );
        assert!(matches!(
            ss.lookup(&game(), &Prefs::default()),
            Lookup::Unavailable(_)
        ));
        let unknown = Identity {
            system: "nope".into(),
            platforms: vec![],
            ..game()
        };
        assert_eq!(ss.lookup(&unknown, &Prefs::default()), Lookup::Unsupported);
    }

    #[test]
    fn stops_before_the_quota_runs_out() {
        let http = Arc::new(FakeHttp::new());
        http.on(
            "jeuInfos.php",
            200,
            JSON.replace("\"requeststoday\": \"120\"", "\"requeststoday\": \"19990\""),
        );
        let mut ss = source(&http, true);
        assert!(matches!(
            ss.lookup(&game(), &Prefs::default()),
            Lookup::Found(_)
        ));
        assert_eq!(
            ss.lookup(&game(), &Prefs::default()),
            Lookup::Quota { until: None }
        );
        assert_eq!(
            http.calls().len(),
            1,
            "no request once the margin is reached"
        );
    }

    #[test]
    fn small_parsers() {
        assert_eq!(players("1-4"), Some((1, 4)));
        assert_eq!(players("2"), Some((1, 2)));
        assert_eq!(players("?"), None);
        assert_eq!(date("1994").as_deref(), Some("1994-01-01"));
        assert_eq!(date("1994-07").as_deref(), Some("1994-07-01"));
        assert_eq!(date("1994-07-28").as_deref(), Some("1994-07-28"));
        assert_eq!(date("juillet"), None);
        assert_eq!(esrb_age("E10+"), Some(10));
        assert_eq!(esrb_age("M"), Some(17));
    }
}
