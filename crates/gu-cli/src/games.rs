//! The library and its scraper, on the console.

use super::*;

impl Console<'_> {
    pub(super) fn import(&self) -> anyhow::Result<String> {
        let started = std::time::Instant::now();
        let (r, warnings) = run_import(self.paths, self.settings, self.home)?;
        let mut out: String = warnings.iter().map(|w| format!("warning: {w}\n")).collect();
        out.push_str(&format!(
            "added {} · updated {} · missing {} · reattached {} · purged {} · {:.1} s\n",
            r.added,
            r.updated,
            r.removed,
            r.reattached,
            r.purged,
            started.elapsed().as_secs_f32()
        ));
        Ok(out)
    }

    pub(super) fn resolve(&self, arg: &str) -> anyhow::Result<String> {
        let lib = self.library()?;
        let src = self.sources();
        let id = game_ref(&lib, arg)?;
        let target = prepare(&src, &lib, id, None, &RealEnv)?;
        Ok(serde_json::to_string_pretty(&target)? + "\n")
    }

    pub(super) fn list(&self, what: &str, limit: u32) -> anyhow::Result<String> {
        let lib = self.library()?;
        Ok(serde_json::to_string_pretty(&list(&lib, what, limit)?)? + "\n")
    }

    pub(super) fn scrape(&self, scope: &str, overwrite: bool) -> anyhow::Result<String> {
        let lib = Mutex::new(self.library()?);
        let now = || gu_core::time::now();
        let scope = parse_scope(&locked(&lib), scope)?;
        let queued = locked(&lib).enqueue_scrape(&scope, overwrite, None, now())?;
        let http: Arc<dyn Http> = Arc::new(http()?);
        let (mut engine, warnings) = build_engine(
            &self.settings.scraper,
            http.clone(),
            &self.paths.scraper_cache_dir(),
            &KeyringSecrets,
        );
        for w in warnings {
            println!("warning: {w}");
        }
        println!("{queued} game(s) queued");
        let ctx = ScrapeCtx {
            settings: self.settings.scraper.clone(),
            write_back: self.settings.esde.write_back,
            sources: Arc::new(load_sources(
                self.settings,
                self.home,
                &self.paths.systems_dir(),
            )),
            gu_media: self.paths.media_dir(),
            http,
        };
        loop {
            match run_next(&ctx, &mut engine, &lib, now())? {
                JobResult::Done(l) => println!("{}", line_text(&l)),
                JobResult::Later { line, wait } => {
                    println!("{}", line_text(&line));
                    if wait > 0 {
                        return Ok("no answer from the network: the queue is kept\n".into());
                    }
                }
                JobResult::Quota { until } => {
                    let at = gu_core::time::local(until, "%d/%m %H:%M").unwrap_or_default();
                    return Ok(format!("quota reached: the queue resumes after {at}\n"));
                }
                JobResult::Empty => return Ok("done\n".into()),
            }
        }
    }

    pub(super) fn scraper_login(&self, dev: bool) -> anyhow::Result<String> {
        let (login, password) = (read_line()?, read_line()?);
        let (login, password) = (login.trim(), password.trim_end_matches(['\r', '\n']));
        if dev {
            credentials::set_dev(&KeyringSecrets, login, password)?;
        } else {
            credentials::set_user(&KeyringSecrets, login, password)?;
        }
        Ok(if login.is_empty() {
            "account removed\n"
        } else {
            "account saved\n"
        }
        .into())
    }
}

/// One line of `--scrape` output.
pub fn line_text(l: &ScrapeLine) -> String {
    let mark = match l.status {
        LineStatus::Found => "✓",
        LineStatus::NameOnly => "≈",
        LineStatus::NotFound => "✕",
        LineStatus::Complete => "—",
        LineStatus::Error => "!",
    };
    let fields: Vec<String> = l
        .fields
        .iter()
        .map(|f| format!("{f:?}").to_lowercase())
        .collect();
    let media: Vec<&str> = l.media.iter().map(|m| m.as_str()).collect();
    let mut s = format!("{mark} {}", l.name);
    if !fields.is_empty() {
        s.push_str(&format!(" · {}", fields.join(", ")));
    }
    if !media.is_empty() {
        s.push_str(&format!(" · {}", media.join(", ")));
    }
    if let Some(m) = &l.matched_by {
        s.push_str(&format!(" ({m})"));
    }
    for e in &l.errors {
        s.push_str(&format!("\n    {e}"));
    }
    s
}
