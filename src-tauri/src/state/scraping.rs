//! The queue of texts and images to look for.

use super::*;
use crate::events::{QuotaView, ScrapeStatus};
use gu_app::credentials::{self as creds};
use gu_app::scrape_run::{build_engine, run_next, JobResult, ScrapeCtx};
use gu_core::MediaKind;
use gu_library::ScrapeScope;
use std::sync::atomic::Ordering;
use std::sync::mpsc;

impl AppState {
    pub fn set_scrape_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.scraping.waker) = Some(tx);
    }

    pub fn wake_scraper(&self) {
        if let Some(tx) = locked(&self.scraping.waker).as_ref() {
            let _ = tx.send(());
        }
    }

    /// Queues games; `overwrite` defaults to the setting. Refused outside Full mode.
    pub fn scrape(
        &self,
        scope: ScrapeScope,
        overwrite: Option<bool>,
        kinds: Option<Vec<MediaKind>>,
    ) -> anyhow::Result<usize> {
        let ow = overwrite.unwrap_or(self.settings().scraper.overwrite);
        let now = gu_core::time::now();
        let n = self.edit(|l| l.enqueue_scrape(&scope, ow, kinds.as_deref(), now))?;
        self.wake_scraper();
        Ok(n)
    }

    pub fn scrape_status(&self) -> ScrapeStatus {
        let mut st = locked(&self.scraping.status).clone();
        let now = gu_core::time::now();
        {
            let lib = locked(&self.lib);
            st.queued = lib.scrape_queue_len().unwrap_or(0);
            if let Ok(Some(q)) = lib.quota("screenscraper") {
                st.quota = Some(QuotaView {
                    used: q.used,
                    max: q.max,
                });
                st.waiting_until = q.blocked_until.filter(|b| *b > now);
            }
        }
        let s = self.settings();
        st.overwrite = s.scraper.overwrite;
        st.sources = s.scraper.sources.clone();
        st.account = creds::user(self.platform.secrets.as_ref()).map(|c| c.id);
        st.has_dev = creds::dev(self.platform.secrets.as_ref()).is_some();
        st
    }

    pub fn set_scrape_paused(&self, paused: bool) {
        locked(&self.scraping.status).paused = paused;
        self.wake_scraper();
    }

    pub fn clear_scrape(&self) -> anyhow::Result<usize> {
        self.require_full()?;
        let n = locked(&self.lib).clear_scrape_jobs()?;
        locked(&self.scraping.status).done = 0;
        Ok(n)
    }

    pub fn set_scraper_account(&self, login: &str, password: &str) -> anyhow::Result<()> {
        self.require_full()?;
        creds::set_user(self.platform.secrets.as_ref(), login, password)?;
        self.scraping.engine_stale.store(true, Ordering::SeqCst);
        self.wake_scraper();
        Ok(())
    }

    pub fn set_scrape_overwrite(&self, on: bool) -> anyhow::Result<()> {
        self.require_full()?;
        self.update_settings(|s| s.scraper.overwrite = on)?;
        Ok(())
    }

    /// The scraper may work now: not paused, not during a game, queue not empty, no quota wait.
    pub fn scrape_ready(&self, now: i64) -> bool {
        if locked(&self.scraping.status).paused
            || (self.in_game() && !self.settings().scraper.during_game)
        {
            return false;
        }
        let lib = locked(&self.lib);
        let blocked = lib
            .quota("screenscraper")
            .ok()
            .flatten()
            .and_then(|q| q.blocked_until)
            .is_some_and(|b| b > now);
        lib.scrape_queue_len().unwrap_or(0) > 0 && !blocked
    }

    /// Does the next job of the queue.
    pub fn scrape_step(&self, now: i64) -> anyhow::Result<JobResult> {
        let http = self.http()?;
        let s = self.settings();
        // Read before taking the engine: `sources()` may read the settings, and a settings change
        // must never wait for a job.
        let sources = self.sources();
        let mut engine = locked(&self.scraping.engine);
        if engine.is_none() || self.scraping.engine_stale.swap(false, Ordering::SeqCst) {
            let (e, warnings) = build_engine(
                &s.scraper,
                http.clone(),
                &self.paths.scraper_cache_dir(),
                self.platform.secrets.as_ref(),
            );
            for w in &warnings {
                tracing::warn!("scraper: {w}");
            }
            locked(&self.scraping.status).warnings = warnings;
            *engine = Some(e);
        }
        let current = {
            let l = locked(&self.lib);
            l.next_scrape_job()?
                .and_then(|j| l.summary(j.game_id).ok().flatten())
                .map(|g| g.name)
        };
        {
            let mut st = locked(&self.scraping.status);
            st.running = true;
            st.current = current;
        }
        let ctx = ScrapeCtx {
            settings: s.scraper.clone(),
            write_back: s.esde.write_back,
            sources,
            gu_media: self.paths.media_dir(),
            http,
        };
        let r = run_next(&ctx, engine.as_mut().expect("built"), &self.lib, now);
        drop(engine);
        let mut st = locked(&self.scraping.status);
        st.running = false;
        st.current = None;
        match &r {
            Ok(JobResult::Done(line)) => {
                st.done += 1;
                st.recent.insert(0, line.clone());
                st.recent.truncate(20);
                if !line.fields.is_empty() {
                    drop(st);
                    self.wake_esde_writer();
                }
            }
            Ok(JobResult::Later { line, .. }) if !line.fields.is_empty() => {
                drop(st);
                self.wake_esde_writer();
            }
            Ok(JobResult::Empty) => st.done = 0,
            _ => {}
        }
        r
    }
}
