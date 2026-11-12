//! libretro thumbnails (`thumbnails.libretro.com`), named like No-Intro ROMs. Folder index
//! pages are cached for a month; exact name first, then the same title in the preferred region.

use crate::http::{cached, enc, Http, MONTH};
use crate::names::{libretro_safe, region_rank, title_key};
use crate::{platforms, Found, Identity, Lookup, MatchedBy, MediaRef, Prefs, Source};
use gu_core::MediaKind;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const BASE: &str = "https://thumbnails.libretro.com/";
const TYPES: [(MediaKind, &str); 4] = [
    (MediaKind::Cover, "Named_Boxarts"),
    (MediaKind::Screenshot, "Named_Snaps"),
    (MediaKind::Titlescreen, "Named_Titles"),
    (MediaKind::Marquee, "Named_Logos"),
];

#[derive(Default)]
struct Index {
    names: HashSet<String>,
    by_title: HashMap<String, Vec<String>>,
}

pub struct Libretro {
    http: Arc<dyn Http>,
    dir: PathBuf,
    index: HashMap<(String, &'static str), Index>,
}

/// Percent-decoding of an `href`.
pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The HTML entities of an index page.
pub fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

impl Libretro {
    pub fn new(http: Arc<dyn Http>, dir: PathBuf) -> Self {
        Self {
            http,
            dir,
            index: HashMap::new(),
        }
    }

    fn list(&mut self, folder: &str, ty: &'static str) -> &Index {
        let key = (folder.to_string(), ty);
        if !self.index.contains_key(&key) {
            static HREF: OnceLock<Regex> = OnceLock::new();
            let re = HREF.get_or_init(|| Regex::new(r#"href="([^"]+)\.png""#).expect("regex"));
            let url = format!("{BASE}{}/{ty}/", enc(folder));
            let file = self
                .dir
                .join(libretro_safe(folder))
                .join(format!("{ty}.html"));
            let page = cached(self.http.as_ref(), &file, &url, MONTH)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let mut idx = Index::default();
            for c in re.captures_iter(&page) {
                let name = unescape(&decode(&c[1]));
                idx.by_title
                    .entry(title_key(&name))
                    .or_default()
                    .push(name.clone());
                idx.names.insert(name);
            }
            self.index.insert(key.clone(), idx);
        }
        &self.index[&key]
    }
}

/// Best thumbnail name for the candidates, and how it was matched.
fn choose(
    idx: &Index,
    candidates: &[(String, MatchedBy)],
    regions: &[String],
) -> Option<(String, MatchedBy)> {
    for (c, by) in candidates {
        let exact = libretro_safe(c);
        if idx.names.contains(&exact) {
            let by = if *by == MatchedBy::Name {
                MatchedBy::FileName
            } else {
                *by
            };
            return Some((exact, by));
        }
    }
    for (c, by) in candidates {
        if let Some(list) = idx.by_title.get(&title_key(c)) {
            let best = list
                .iter()
                .min_by_key(|n| (region_rank(n, regions), n.len()))
                .expect("non-empty");
            return Some((best.clone(), *by));
        }
    }
    None
}

impl Source for Libretro {
    fn id(&self) -> &'static str {
        "libretro"
    }

    fn lookup(&mut self, g: &Identity, prefs: &Prefs) -> Lookup {
        let Some(p) = platforms::find(&g.system, &g.platforms).filter(|p| !p.libretro.is_empty())
        else {
            return Lookup::Unsupported;
        };
        let mut candidates: Vec<(String, MatchedBy)> = Vec::new();
        if let Some(inner) = &g.inner_name {
            let s = inner.rsplit_once('.').map_or(inner.as_str(), |(a, _)| a);
            candidates.push((s.to_string(), MatchedBy::Name));
        }
        candidates.push((g.stem.clone(), MatchedBy::Name));
        if let Some(t) = &g.id_title {
            candidates.push((t.clone(), MatchedBy::Id));
        }
        candidates.push((g.name.clone(), MatchedBy::Name));
        let mut found = Found::default();
        let mut best: Option<MatchedBy> = None;
        for (kind, ty) in TYPES {
            for folder in p.libretro {
                let idx = self.list(folder, ty);
                if let Some((name, by)) = choose(idx, &candidates, &prefs.regions) {
                    found.media.push(MediaRef {
                        kind,
                        url: format!("{BASE}{}/{ty}/{}.png", enc(folder), enc(&name)),
                        ext: "png".into(),
                    });
                    best = Some(match best {
                        Some(MatchedBy::FileName) => MatchedBy::FileName,
                        _ => by,
                    });
                    break;
                }
            }
        }
        match best {
            None => Lookup::NotFound,
            Some(by) => {
                found.matched_by = by;
                Lookup::Found(Box::new(found))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::FakeHttp;

    const BOXARTS: &str = r#"<html><body>
<a href="Super%20Metroid%20%28Japan%2C%20USA%29.png">x</a>
<a href="Super%20Metroid%20%28Europe%29%20%28En%2CFr%2CDe%29.png">x</a>
<a href="Mario%20_%20Luigi%20%28USA%29.png">x</a>
</body></html>"#;

    fn game(stem: &str) -> Identity {
        Identity {
            system: "snes".into(),
            platforms: vec!["snes".into()],
            file_name: format!("{stem}.zip"),
            stem: stem.into(),
            name: stem.into(),
            ..Identity::default()
        }
    }

    #[test]
    fn exact_names_then_titles_in_the_preferred_region() {
        let http = Arc::new(FakeHttp::new());
        http.on("Named_Boxarts/", 200, BOXARTS);
        http.on(
            "Named_Snaps/",
            200,
            "<a href=\"Super%20Metroid%20%28Japan%2C%20USA%29.png\">",
        );
        let tmp = tempfile::tempdir().unwrap();
        let mut lr = Libretro::new(http.clone(), tmp.path().to_path_buf());

        let Lookup::Found(f) = lr.lookup(&game("Super Metroid (France)"), &Prefs::default()) else {
            panic!()
        };
        assert_eq!(f.matched_by, MatchedBy::Name);
        assert_eq!(f.media.len(), 2);
        assert_eq!(
            f.media[0].url,
            "https://thumbnails.libretro.com/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System/Named_Boxarts/Super%20Metroid%20%28Europe%29%20%28En%2CFr%2CDe%29.png"
        );
        assert_eq!(f.media[1].kind, MediaKind::Screenshot);

        let Lookup::Found(f) = lr.lookup(&game("Mario & Luigi (USA)"), &Prefs::default()) else {
            panic!()
        };
        assert_eq!(f.matched_by, MatchedBy::FileName, "exact libretro name");
        assert_eq!(
            lr.lookup(&game("Unknown (USA)"), &Prefs::default()),
            Lookup::NotFound
        );
        let calls = http.calls().len();
        lr.lookup(&game("Super Metroid (Europe)"), &Prefs::default());
        assert_eq!(http.calls().len(), calls, "index pages are kept");

        let switch = Identity {
            system: "switch".into(),
            platforms: vec![],
            ..game("x")
        };
        assert_eq!(lr.lookup(&switch, &Prefs::default()), Lookup::Unsupported);
    }

    #[test]
    fn decoding() {
        assert_eq!(decode("A%20%26amp%3B%20B"), "A &amp; B");
        assert_eq!(unescape("A &amp; B &#39;s"), "A & B 's");
    }
}
