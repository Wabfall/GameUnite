//! Sources asked in order, each only for what is still missing; results merged (the first
//! source wins for each field and media kind); a quota stops the whole game (spec §9).

use crate::titledb::TitleDb;
use crate::{Found, Identity, Lookup, MatchedBy, MediaRef, Prefs, ScrapeField, Source};
use gu_core::MediaKind;

/// What a game still lacks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Want {
    pub fields: Vec<ScrapeField>,
    pub kinds: Vec<MediaKind>,
}

impl Want {
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.kinds.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SourceResult {
    Found {
        matched_by: MatchedBy,
        detail: String,
    },
    NotFound,
    /// Not asked (nothing left to find, already answered, no data for this platform).
    Skipped,
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done {
        found: Found,
        results: Vec<(&'static str, SourceResult)>,
    },
    /// A source ran out of quota: nothing is kept for this game, it is done again later.
    Quota {
        source: &'static str,
        until: Option<i64>,
    },
}

pub struct Engine {
    sources: Vec<Box<dyn Source>>,
    titles: Option<TitleDb>,
}

fn covered(f: &Found, w: &Want) -> bool {
    w.fields.iter().all(|x| f.fields.has(*x))
        && w.kinds.iter().all(|k| f.media.iter().any(|m| m.kind == *k))
}

impl Engine {
    pub fn new(sources: Vec<Box<dyn Source>>, titles: Option<TitleDb>) -> Self {
        Self { sources, titles }
    }

    pub fn source_ids(&self) -> Vec<&'static str> {
        self.sources.iter().map(|s| s.id()).collect()
    }

    /// `(used, max)` of the first source with a quota.
    pub fn quota(&self) -> Option<(u32, u32)> {
        self.sources.iter().find_map(|s| s.quota())
    }

    /// `skip(source)`: true when that source must not be asked for this game.
    pub fn run(
        &mut self,
        game: &Identity,
        prefs: &Prefs,
        want: &Want,
        skip: &dyn Fn(&str) -> bool,
    ) -> Outcome {
        let mut game = game.clone();
        if game.id_title.is_none() {
            if let Some(t) = self.titles.as_mut() {
                game.id_title = t.title(&game);
            }
        }
        let mut merged = Found::default();
        let mut results = Vec::new();
        for src in self.sources.iter_mut() {
            let id = src.id();
            if covered(&merged, want) || skip(id) {
                results.push((id, SourceResult::Skipped));
                continue;
            }
            match src.lookup(&game, prefs) {
                Lookup::Found(f) => {
                    results.push((
                        id,
                        SourceResult::Found {
                            matched_by: f.matched_by,
                            detail: f.describe(),
                        },
                    ));
                    merged.fields.fill_from(&f.fields);
                    for m in f.media {
                        if !merged.media.iter().any(|x: &MediaRef| x.kind == m.kind) {
                            merged.media.push(m);
                        }
                    }
                }
                Lookup::NotFound => results.push((id, SourceResult::NotFound)),
                Lookup::Unsupported => results.push((id, SourceResult::Skipped)),
                Lookup::Quota { until } => return Outcome::Quota { source: id, until },
                Lookup::Unavailable(e) => results.push((id, SourceResult::Error(e))),
            }
        }
        Outcome::Done {
            found: merged,
            results,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScrapedFields;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct Stub {
        id: &'static str,
        answer: Lookup,
        calls: Arc<AtomicUsize>,
    }

    impl Source for Stub {
        fn id(&self) -> &'static str {
            self.id
        }
        fn lookup(&mut self, _: &Identity, _: &Prefs) -> Lookup {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.answer.clone()
        }
    }

    fn found(desc: Option<&str>, genre: Option<&str>, cover: Option<&str>) -> Lookup {
        Lookup::Found(Box::new(Found {
            fields: ScrapedFields {
                description: desc.map(String::from),
                genre: genre.map(String::from),
                ..ScrapedFields::default()
            },
            media: cover
                .map(|u| {
                    vec![MediaRef {
                        kind: MediaKind::Cover,
                        url: u.into(),
                        ext: "png".into(),
                    }]
                })
                .unwrap_or_default(),
            matched_by: MatchedBy::Checksum,
        }))
    }

    fn engine(answers: Vec<(&'static str, Lookup)>) -> (Engine, Vec<Arc<AtomicUsize>>) {
        let mut counters = Vec::new();
        let sources: Vec<Box<dyn Source>> = answers
            .into_iter()
            .map(|(id, answer)| {
                let calls = Arc::new(AtomicUsize::new(0));
                counters.push(calls.clone());
                Box::new(Stub { id, answer, calls }) as Box<dyn Source>
            })
            .collect();
        (Engine::new(sources, None), counters)
    }

    fn want() -> Want {
        Want {
            fields: vec![ScrapeField::Description, ScrapeField::Genre],
            kinds: vec![MediaKind::Cover],
        }
    }

    #[test]
    fn merges_in_order_and_stops_when_covered() {
        let (mut e, calls) = engine(vec![
            ("a", found(Some("A desc"), None, Some("a.png"))),
            ("b", Lookup::NotFound),
            ("c", found(Some("C desc"), Some("RPG"), Some("c.png"))),
            ("d", found(None, Some("Other"), None)),
        ]);
        let Outcome::Done { found, results } =
            e.run(&Identity::default(), &Prefs::default(), &want(), &|_| false)
        else {
            panic!()
        };
        assert_eq!(found.fields.description.as_deref(), Some("A desc"));
        assert_eq!(found.fields.genre.as_deref(), Some("RPG"));
        assert_eq!(found.media[0].url, "a.png", "the first source wins");
        assert_eq!(calls[3].load(Ordering::SeqCst), 0, "nothing left to ask");
        assert_eq!(results[1], ("b", SourceResult::NotFound));
        assert_eq!(results[3], ("d", SourceResult::Skipped));
        assert!(
            matches!(&results[0].1, SourceResult::Found { detail, .. } if detail == "fields, cover")
        );
    }

    #[test]
    fn quota_stops_everything_and_skips_are_respected() {
        let (mut e, calls) = engine(vec![
            ("ss", Lookup::Quota { until: Some(99) }),
            ("lb", found(Some("x"), None, None)),
        ]);
        assert_eq!(
            e.run(&Identity::default(), &Prefs::default(), &want(), &|_| false),
            Outcome::Quota {
                source: "ss",
                until: Some(99)
            }
        );
        assert_eq!(calls[1].load(Ordering::SeqCst), 0);
        let Outcome::Done { results, .. } =
            e.run(&Identity::default(), &Prefs::default(), &want(), &|s| {
                s == "ss"
            })
        else {
            panic!()
        };
        assert_eq!(results[0], ("ss", SourceResult::Skipped));
        assert_eq!(calls[0].load(Ordering::SeqCst), 1);
    }

    #[test]
    fn unavailable_sources_are_reported_and_passed() {
        let (mut e, _) = engine(vec![
            ("ss", Lookup::Unavailable("no developer credentials".into())),
            ("lb", found(Some("x"), Some("y"), Some("z"))),
        ]);
        let Outcome::Done { found, results } =
            e.run(&Identity::default(), &Prefs::default(), &want(), &|_| false)
        else {
            panic!()
        };
        assert_eq!(
            results[0].1,
            SourceResult::Error("no developer credentials".into())
        );
        assert_eq!(found.media.len(), 1);
        assert!(Want::default().is_empty());
    }
}
