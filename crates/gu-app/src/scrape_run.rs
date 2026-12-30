//! One scraper job at a time (spec §9): what the game lacks, its identity, the sources, the
//! media written in ES-DE's layout, the result applied to the library. The library is not
//! locked during network requests.

use crate::credentials::{self, Secrets};
use crate::media_files::{media_root, media_target, store_media};
use crate::pipeline::{Sources, PC_SYSTEM};
use crate::settings::ScraperSettings;
use gu_core::locked;
use gu_core::{GameId, MediaKind};
use gu_library::{Library, ScrapeField, ScrapeJob, ScrapeScope, ScrapeTarget, SourceState};
use gu_scraper::engine::{Engine, Outcome, SourceResult, Want};
use gu_scraper::http::Http;
use gu_scraper::identity::{identify, RomRef};
use gu_scraper::launchbox::LaunchBox;
use gu_scraper::libretro::Libretro;
use gu_scraper::screenscraper::ScreenScraper;
use gu_scraper::titledb::TitleDb;
use gu_scraper::{Found, MatchedBy, Prefs, Source};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use ts_rs::TS;

/// Larger media files are not kept (a broken answer, a huge video).
pub const MAX_MEDIA: usize = 150 << 20;

/// Times a game is asked for again when some of its files could not be downloaded, and when
/// nothing answered at all.
const RETRIES: u32 = 5;
const RETRIES_OFFLINE: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LineStatus {
    /// Found by sums, internal id or file name.
    Found,
    /// Found by the name only: may be the wrong game.
    NameOnly,
    NotFound,
    /// Nothing left to look for.
    Complete,
    Error,
}

/// One game done by the scraper (Scraper screen, command line).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScrapeLine {
    #[ts(type = "number")]
    pub id: GameId,
    pub name: String,
    pub status: LineStatus,
    pub fields: Vec<ScrapeField>,
    pub media: Vec<MediaKind>,
    /// Best way a source matched it: `checksum`, `id`, `file_name`, `name`.
    pub matched_by: Option<String>,
    /// Sources or files that failed (network, credentials).
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum JobResult {
    Done(ScrapeLine),
    /// Out of quota: nothing is asked before `until`.
    Quota {
        until: i64,
    },
    /// The network failed (Android cuts it for an app in the background): the game is done
    /// again, not before `wait` seconds.
    Later {
        line: ScrapeLine,
        wait: u64,
    },
    /// The queue is empty.
    Empty,
}

pub struct ScrapeCtx {
    pub settings: ScraperSettings,
    /// ES-DE compatibility (`esde.writeBack`): media go to its `downloaded_media`.
    pub write_back: bool,
    pub sources: Arc<Sources>,
    pub gu_media: PathBuf,
    pub http: Arc<dyn Http>,
}

/// The sources of `settings.sources`, in order; warnings say which were left out and why.
pub fn build_engine(
    settings: &ScraperSettings,
    http: Arc<dyn Http>,
    cache: &Path,
    secrets: &dyn Secrets,
) -> (Engine, Vec<String>) {
    let mut sources: Vec<Box<dyn Source>> = Vec::new();
    let mut warnings = Vec::new();
    for id in &settings.sources {
        match id.as_str() {
            "screenscraper" => match credentials::dev(secrets) {
                Some(dev) => sources.push(Box::new(ScreenScraper::new(
                    http.clone(),
                    dev,
                    credentials::user(secrets),
                ))),
                None => warnings.push(
                    "ScreenScraper: not available in this version, the other sources are used"
                        .into(),
                ),
            },
            "launchbox" => sources.push(Box::new(LaunchBox::new(
                http.clone(),
                cache.join("launchbox"),
            ))),
            "libretro" => sources.push(Box::new(Libretro::new(
                http.clone(),
                cache.join("libretro"),
            ))),
            other => warnings.push(format!("unknown scraper source {other}")),
        }
    }
    (
        Engine::new(sources, Some(TitleDb::new(http, cache.join("titles")))),
        warnings,
    )
}

/// Fields and media kinds a job asks for a game: missing ones (all with `overwrite`), never
/// locked fields; an image job (`kinds`) asks no field.
pub fn want(s: &ScraperSettings, job: &ScrapeJob, t: &ScrapeTarget) -> Want {
    let fields = if job.kinds.is_some() {
        Vec::new()
    } else {
        s.fields
            .iter()
            .copied()
            .filter(|f| !t.locked.contains(f) && (job.overwrite || t.empty.contains(f)))
            .collect()
    };
    let kinds = job
        .kinds
        .clone()
        .unwrap_or_else(|| s.media.clone())
        .into_iter()
        .filter(|k| job.overwrite || !t.media.contains(k))
        .collect();
    Want { fields, kinds }
}

/// Local midnight after `now`, plus 5 minutes: when ScreenScraper's day starts again.
pub fn next_day(now: i64) -> i64 {
    gu_core::time::next_day(now, 5).unwrap_or(now + 86_400)
}

/// `all`, `system:<id>`, or a game (`<system>/<file>`, `steam:<appid>`).
pub fn parse_scope(lib: &Library, arg: &str) -> anyhow::Result<ScrapeScope> {
    Ok(match arg.split_once(':') {
        _ if arg == "all" => ScrapeScope::All,
        Some(("system", id)) => ScrapeScope::System { id: id.into() },
        _ => ScrapeScope::Game {
            id: crate::resolve::game_ref(lib, arg)?,
        },
    })
}

/// Does the first job of the queue.
pub fn run_next(
    ctx: &ScrapeCtx,
    engine: &mut Engine,
    lib: &Mutex<Library>,
    now: i64,
) -> anyhow::Result<JobResult> {
    let (job, target, states) = match next_job(engine, lib, now)? {
        Next::Job(job, target, states) => (job, *target, states),
        Next::Nothing(result) => return Ok(result),
    };
    let want = want(&ctx.settings, &job, &target);
    let mut line = ScrapeLine {
        id: target.id,
        name: target.name.clone(),
        status: LineStatus::Complete,
        fields: Vec::new(),
        media: Vec::new(),
        matched_by: None,
        errors: Vec::new(),
    };
    if want.is_empty() {
        locked(lib).finish_scrape_job(target.id)?;
        return Ok(JobResult::Done(line));
    }
    let fresh = job.forced || job.overwrite;
    let skip = |src: &str| {
        !fresh
            && states.get(src).is_some_and(|s| {
                s.status == "found"
                    || (s.status == "not_found" && s.retry_after.is_some_and(|r| r > now))
            })
    };
    let (found, results) = match ask(ctx, engine, &target, &want, &skip) {
        Outcome::Quota { until, .. } => {
            let until = until.unwrap_or_else(|| next_day(now));
            let (used, max) = engine.quota().unwrap_or((0, 0));
            locked(lib).set_quota("screenscraper", used, max, Some(until))?;
            return Ok(JobResult::Quota { until });
        }
        Outcome::Done { found, results } => (found, results),
    };
    let files = download(ctx, &target, &want, &found, &mut line.errors);

    let mut l = locked(lib);
    for (kind, path) in &files.written {
        l.set_media(target.id, *kind, path)?;
    }
    line.media = files.written.iter().map(|(k, _)| *k).collect();
    line.fields = l.apply_scrape(target.id, &found.fields, job.overwrite, &want.fields)?;
    let retry = now + i64::from(ctx.settings.retry_days) * 86_400;
    let answers = record(&mut l, target.id, &results, files.cut_short, now, retry)?;
    line.errors.extend_from_slice(&answers.errors);
    if let Some((used, max)) = engine.quota() {
        l.set_quota("screenscraper", used, max, None)?;
    }
    let offline = answers.matched.is_empty()
        && !answers.not_found
        && results
            .iter()
            .any(|(_, r)| matches!(r, SourceResult::Error(_)));
    let again =
        (offline && job.attempts < RETRIES_OFFLINE) || (files.cut_short && job.attempts < RETRIES);
    if again {
        l.postpone_scrape_job(target.id, offline)?;
    } else {
        l.finish_scrape_job(target.id)?;
    }
    let best = answers.best();
    line.matched_by = best.map(|m| m.as_str().to_string());
    line.status = match best {
        Some(MatchedBy::Name) => LineStatus::NameOnly,
        Some(_) => LineStatus::Found,
        None if answers.not_found => LineStatus::NotFound,
        None if line.errors.is_empty() => LineStatus::Complete,
        None => LineStatus::Error,
    };
    if again {
        // Another game may work at once, unless no file came through.
        let wait = if files.written.is_empty() {
            (30 * u64::from(job.attempts + 1)).min(600)
        } else {
            0
        };
        return Ok(JobResult::Later { line, wait });
    }
    Ok(JobResult::Done(line))
}

/// The first job of the queue whose game still exists, or why there is none to do.
enum Next {
    Job(ScrapeJob, Box<ScrapeTarget>, HashMap<String, SourceState>),
    Nothing(JobResult),
}

fn next_job(engine: &Engine, lib: &Mutex<Library>, now: i64) -> anyhow::Result<Next> {
    loop {
        let mut l = locked(lib);
        if engine.source_ids().contains(&"screenscraper") {
            if let Some(until) = l
                .quota("screenscraper")?
                .and_then(|q| q.blocked_until)
                .filter(|b| *b > now)
            {
                return Ok(Next::Nothing(JobResult::Quota { until }));
            }
        }
        let Some(job) = l.next_scrape_job()? else {
            return Ok(Next::Nothing(JobResult::Empty));
        };
        match l.scrape_target(job.game_id)? {
            Some(t) => {
                let states = l.source_states(t.id)?;
                return Ok(Next::Job(job, Box::new(t), states));
            }
            None => l.finish_scrape_job(job.game_id)?,
        }
    }
}

/// Asks the sources about the game, by its file and its name.
fn ask(
    ctx: &ScrapeCtx,
    engine: &mut Engine,
    target: &ScrapeTarget,
    want: &Want,
    skip: &dyn Fn(&str) -> bool,
) -> Outcome {
    let file = (target.system_id != PC_SYSTEM).then(|| target.rom_dir.join(&target.path));
    let identity = identify(&RomRef {
        system: &target.system_id,
        platforms: &target.platform_ids,
        file: file.as_deref(),
        rel_path: &target.path,
        is_dir: target.is_dir,
        name: &target.name,
    });
    let prefs = Prefs {
        regions: ctx.settings.regions.clone(),
        languages: ctx.settings.languages.clone(),
    };
    engine.run(&identity, &prefs, want, skip)
}

/// The pictures and videos put on the disk.
struct Files {
    written: Vec<(MediaKind, PathBuf)>,
    /// Some may well arrive next time, unlike a 404.
    cut_short: bool,
}

fn download(
    ctx: &ScrapeCtx,
    target: &ScrapeTarget,
    want: &Want,
    found: &Found,
    errors: &mut Vec<String>,
) -> Files {
    let root = media_root(
        &ctx.sources,
        ctx.write_back,
        &ctx.gu_media,
        &target.system_id,
    );
    let mut files = Files {
        written: Vec::new(),
        cut_short: false,
    };
    for m in found.media.iter().filter(|m| want.kinds.contains(&m.kind)) {
        let error = match ctx.http.get(&m.url) {
            Ok(r) if r.status == 200 && !r.body.is_empty() && r.body.len() <= MAX_MEDIA => {
                let path = media_target(
                    &root,
                    &target.system_id,
                    &target.path,
                    target.is_dir,
                    m.kind,
                    &m.ext,
                );
                match store_media(&path, &r.body) {
                    Ok(()) => {
                        files.written.push((m.kind, path));
                        continue;
                    }
                    Err(e) => e.to_string(),
                }
            }
            Ok(r) => {
                files.cut_short |= r.status == 429 || r.status >= 500;
                format!("HTTP {}", r.status)
            }
            Err(e) => {
                files.cut_short = true;
                e.to_string()
            }
        };
        errors.push(format!("{}: {error}", m.kind.as_str()));
    }
    files
}

/// What the sources answered.
#[derive(Default)]
struct Answers {
    matched: Vec<MatchedBy>,
    not_found: bool,
    errors: Vec<String>,
}

impl Answers {
    /// How the game was recognised: by its file rather than by its name.
    fn best(&self) -> Option<MatchedBy> {
        let by_file = self.matched.iter().find(|m| **m != MatchedBy::Name);
        by_file.or(self.matched.first()).copied()
    }
}

/// Remembers which source knows the game, so as not to ask again before `retry`.
fn record(
    lib: &mut Library,
    id: GameId,
    results: &[(&'static str, SourceResult)],
    cut_short: bool,
    now: i64,
    retry: i64,
) -> anyhow::Result<Answers> {
    let mut answers = Answers::default();
    for (src, res) in results {
        match res {
            SourceResult::Found { matched_by, detail } => {
                // Not done while a file is missing: the source must be asked again.
                if !cut_short {
                    let by = Some(matched_by.as_str());
                    lib.record_source(id, src, "found", by, Some(detail), now, None)?;
                }
                answers.matched.push(*matched_by);
            }
            SourceResult::NotFound => {
                lib.record_source(id, src, "not_found", None, None, now, Some(retry))?;
                answers.not_found = true;
            }
            SourceResult::Error(e) => answers.errors.push(format!("{src}: {e}")),
            SourceResult::Skipped => {}
        }
    }
    Ok(answers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::MemSecrets;
    use crate::pipeline::{load_sources, run_import};
    use crate::settings::{PcGamesSettings, Settings};
    use gu_core::AppPaths;
    use gu_scraper::http::FakeHttp;

    const SS: &str = include_str!("../../gu-scraper/tests/fixtures/ss-jeuinfos.json");

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                copy_dir(&p, &to.join(e.file_name()));
            } else {
                std::fs::copy(&p, to.join(e.file_name())).unwrap();
            }
        }
    }

    struct Setup {
        _tmp: tempfile::TempDir,
        ctx: ScrapeCtx,
        lib: Mutex<Library>,
        http: Arc<FakeHttp>,
        engine: Engine,
    }

    fn setup(scraper: ScraperSettings) -> Setup {
        let tmp = tempfile::tempdir().unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/esde-basic");
        let esde = tmp.path().join("esde");
        copy_dir(&fixture, &esde);
        let settings = Settings {
            esde_data_dir: Some(esde.join("data")),
            esde_install_dir: Some(esde.join("app")),
            pc_games: PcGamesSettings {
                steam: false,
                epic: false,
                ubisoft: false,
                gog: false,
                ea: false,
                battlenet: false,
                xbox: false,
                riot: false,
                ankama: false,
                minecraft: false,
                amazon: false,
                itch: false,
                rockstar: false,
                hoyoverse: false,
                wargaming: false,
                roblox: false,
                lutris: false,
                launchers: false,
                local: false,
                show_owned: false,
                ..PcGamesSettings::default()
            },
            ..Settings::default()
        };
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let paths = AppPaths::portable(tmp.path());
        run_import(&paths, &settings, &home).unwrap();
        let lib = Mutex::new(Library::open(&paths.db_path()).unwrap());
        let http = Arc::new(FakeHttp::new());
        http.on("jeuInfos.php", 200, SS);
        http.on("mediaJeu.php", 200, "png!");
        http.on("mediaVideoJeu.php", 200, "mp4!");
        http.on("mediaManuelJeu.php", 200, "%PDF");
        let secrets = MemSecrets::default();
        crate::credentials::set_dev(&secrets, "dev", "devpw").unwrap();
        let (engine, warnings) =
            build_engine(&scraper, http.clone(), &paths.scraper_cache_dir(), &secrets);
        assert!(warnings.is_empty(), "{warnings:?}");
        let ctx = ScrapeCtx {
            settings: scraper,
            write_back: true,
            sources: Arc::new(load_sources(&settings, &home, &home.join("systems"))),
            gu_media: paths.media_dir(),
            http: http.clone(),
        };
        Setup {
            _tmp: tmp,
            ctx,
            lib,
            http,
            engine,
        }
    }

    fn ss_only() -> ScraperSettings {
        ScraperSettings {
            sources: vec!["screenscraper".into()],
            ..ScraperSettings::default()
        }
    }

    fn id(s: &Setup, path: &str) -> GameId {
        s.lib
            .lock()
            .unwrap()
            .game_id("snes", path)
            .unwrap()
            .unwrap()
    }

    #[test]
    fn a_game_is_filled_and_its_media_written_for_es_de() {
        let mut s = setup(ss_only());
        let sm = id(&s, "Super Metroid (Europe).zip");
        s.lib
            .lock()
            .unwrap()
            .enqueue_scrape(&ScrapeScope::System { id: "snes".into() }, false, None, 100)
            .unwrap();
        let mut lines = Vec::new();
        loop {
            match run_next(&s.ctx, &mut s.engine, &s.lib, 100).unwrap() {
                JobResult::Done(l) => lines.push(l),
                JobResult::Empty => break,
                JobResult::Quota { .. } | JobResult::Later { .. } => panic!("no quota"),
            }
        }
        let l = lines.iter().find(|l| l.id == sm).unwrap();
        assert_eq!(
            l.status,
            LineStatus::NameOnly,
            "the fixture zip is empty: no matching sum"
        );
        assert!(
            l.fields.contains(&ScrapeField::Name) && l.fields.contains(&ScrapeField::Description)
        );
        assert_eq!(
            l.media,
            vec![
                MediaKind::Cover,
                MediaKind::Screenshot,
                MediaKind::Marquee,
                MediaKind::Video,
                MediaKind::Manual
            ]
        );
        let root = &s.ctx.sources.media_root;
        let cover = root.join("snes/covers/Super Metroid (Europe).png");
        assert_eq!(std::fs::read(&cover).unwrap(), b"png!");
        assert!(root
            .join("snes/videos/Super Metroid (Europe).mp4")
            .is_file());
        assert!(root
            .join("snes/manuals/Super Metroid (Europe).pdf")
            .is_file());
        let lib = s.lib.lock().unwrap();
        assert_eq!(
            lib.media_path(sm, MediaKind::Cover).unwrap().unwrap(),
            cover
        );
        let f = lib.game_fields(sm).unwrap().unwrap();
        assert_eq!(f.name, "Super Metroid (FR)");
        assert_eq!(
            f.description.as_deref(),
            Some("Le dernier Metroid est captif.")
        );
        assert_eq!(
            lib.source_states(sm).unwrap()["screenscraper"].status,
            "found"
        );
        assert_eq!(lib.quota("screenscraper").unwrap().unwrap().used, 120);
        assert!(lib
            .esde_dirty()
            .unwrap()
            .games
            .iter()
            .any(|g| g.id == sm && g.fields.contains(&"meta:desc".to_string())));
        assert!(
            !s.http.calls().iter().any(|c| c.contains("sspassword")),
            "no user account here"
        );
    }

    #[test]
    fn files_the_network_dropped_are_asked_for_again() {
        let mut s = setup(ss_only());
        s.http.on("mediaVideoJeu.php", 0, "");
        s.http.on("mediaJeu.php", 0, "");
        s.http.on("mediaManuelJeu.php", 0, "");
        let sm = id(&s, "Super Metroid (Europe).zip");
        s.lib
            .lock()
            .unwrap()
            .enqueue_scrape(&ScrapeScope::Game { id: sm }, true, None, 100)
            .unwrap();
        let JobResult::Later { line, wait } = run_next(&s.ctx, &mut s.engine, &s.lib, 100).unwrap()
        else {
            panic!("the game must stay queued")
        };
        assert!(line.media.is_empty() && !line.fields.is_empty());
        assert_eq!(wait, 30);
        assert!(s.lib.lock().unwrap().source_states(sm).unwrap().is_empty());

        // The network is back: the pictures come, and the game is done.
        s.http.on("mediaVideoJeu.php", 200, "mp4!");
        s.http.on("mediaJeu.php", 200, "png!");
        s.http.on("mediaManuelJeu.php", 200, "%PDF");
        let JobResult::Done(line) = run_next(&s.ctx, &mut s.engine, &s.lib, 130).unwrap() else {
            panic!()
        };
        assert!(line.media.contains(&MediaKind::Cover));
        let lib = s.lib.lock().unwrap();
        assert_eq!(lib.scrape_queue_len().unwrap(), 0);
        assert_eq!(
            lib.source_states(sm).unwrap()["screenscraper"].status,
            "found"
        );
    }

    #[test]
    fn a_network_that_never_answers_ends_the_job() {
        let mut s = setup(ss_only());
        s.http.on("jeuInfos.php", 0, "");
        let sm = id(&s, "Super Metroid (Europe).zip");
        s.lib
            .lock()
            .unwrap()
            .enqueue_scrape(&ScrapeScope::Game { id: sm }, false, None, 100)
            .unwrap();
        for _ in 0..RETRIES_OFFLINE {
            assert!(matches!(
                run_next(&s.ctx, &mut s.engine, &s.lib, 100).unwrap(),
                JobResult::Later { .. }
            ));
        }
        let JobResult::Done(line) = run_next(&s.ctx, &mut s.engine, &s.lib, 100).unwrap() else {
            panic!()
        };
        assert_eq!(line.status, LineStatus::Error);
        assert_eq!(s.lib.lock().unwrap().scrape_queue_len().unwrap(), 0);
    }

    #[test]
    fn quota_stops_the_queue_until_tomorrow() {
        let mut s = setup(ss_only());
        s.http.on("jeuInfos.php", 430, "quota");
        let sm = id(&s, "Super Metroid (Europe).zip");
        s.lib
            .lock()
            .unwrap()
            .enqueue_scrape(&ScrapeScope::Game { id: sm }, false, None, 100)
            .unwrap();
        let now = 1_800_000_000;
        let JobResult::Quota { until } = run_next(&s.ctx, &mut s.engine, &s.lib, now).unwrap()
        else {
            panic!()
        };
        assert_eq!(until, next_day(now));
        assert!(until > now && until - now <= 86_400 + 3_600);
        assert_eq!(
            s.lib.lock().unwrap().scrape_queue_len().unwrap(),
            1,
            "the game stays queued"
        );
        assert!(
            s.lib.lock().unwrap().source_states(sm).unwrap().is_empty(),
            "nothing marked"
        );
        let calls = s.http.calls().len();
        assert!(matches!(
            run_next(&s.ctx, &mut s.engine, &s.lib, now + 60).unwrap(),
            JobResult::Quota { .. }
        ));
        assert_eq!(s.http.calls().len(), calls, "nothing asked while blocked");
    }

    #[test]
    fn complete_games_need_no_request() {
        let mut s = setup(ScraperSettings {
            fields: vec![ScrapeField::Description],
            media: vec![MediaKind::Cover],
            ..ss_only()
        });
        let ar = id(&s, "ActRaiser (France).zip");
        s.lib
            .lock()
            .unwrap()
            .enqueue_scrape(&ScrapeScope::Game { id: ar }, false, None, 100)
            .unwrap();
        let JobResult::Done(l) = run_next(&s.ctx, &mut s.engine, &s.lib, 100).unwrap() else {
            panic!()
        };
        assert_eq!(l.status, LineStatus::Complete);
        assert!(s.http.calls().is_empty());
    }

    #[test]
    fn what_a_job_wants() {
        let s = ScraperSettings::default();
        let t = ScrapeTarget {
            id: 1,
            system_id: "snes".into(),
            platform_ids: vec![],
            rom_dir: PathBuf::new(),
            path: "A.zip".into(),
            is_dir: false,
            name: "A".into(),
            empty: vec![ScrapeField::Description, ScrapeField::Genre],
            locked: vec![ScrapeField::Genre],
            media: vec![MediaKind::Cover],
        };
        let job = |overwrite, kinds| ScrapeJob {
            game_id: 1,
            overwrite,
            forced: false,
            kinds,
            attempts: 0,
        };
        let w = want(&s, &job(false, None), &t);
        assert_eq!(w.fields, vec![ScrapeField::Description]);
        assert!(!w.kinds.contains(&MediaKind::Cover) && w.kinds.contains(&MediaKind::Video));
        let w = want(&s, &job(true, Some(vec![MediaKind::Cover])), &t);
        assert!(w.fields.is_empty());
        assert_eq!(
            w.kinds,
            vec![MediaKind::Cover],
            "an image job replaces the cover"
        );
        let w = want(&s, &job(true, None), &t);
        assert!(
            !w.fields.contains(&ScrapeField::Genre),
            "never a locked field"
        );
        assert!(w.fields.contains(&ScrapeField::Name));
    }
}
