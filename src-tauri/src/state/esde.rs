//! ES-DE's own files, written when it is closed.

use super::*;
use gu_app::esde_sync::{self, FlushReport, ESDE_PROCESS};
use std::sync::mpsc;

impl AppState {
    pub fn set_esde_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.esde_waker) = Some(tx);
    }

    pub fn wake_esde_writer(&self) {
        if let Some(tx) = locked(&self.esde_waker).as_ref() {
            let _ = tx.send(());
        }
    }

    /// Writes the queue to ES-DE, unless disabled or ES-DE is running.
    pub fn flush_esde(&self) -> anyhow::Result<FlushReport> {
        if !self.settings().esde.write_back {
            return Ok(FlushReport::default());
        }
        let src = self.sources();
        let running = gu_launcher::is_running(ESDE_PROCESS);
        let mut lib = locked(&self.lib);
        let mut report = esde_sync::flush(&mut lib, &src, running)?;
        let c = esde_sync::flush_collections(&mut lib, &src, running)?;
        report.collections = c.written + c.removed;
        report.waiting |= c.waiting;
        report.errors.extend(c.errors);
        Ok(report)
    }
}
