//! A store tool run by GameUnite (Legendary or gogdl): its process, its progress and the
//! pause/resume/cancel operations on it (D2).
//!
//! The runner is injected so the tracker is tested without a real tool.

use crate::{Progress, State};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;

/// What to run, and where it installs.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// The store's library folder; cancel never deletes anything outside it.
    pub library_dir: PathBuf,
    /// The game's own folder, when known (`library_dir/<folder>`).
    pub game_dir: Option<PathBuf>,
}

/// One started process.
pub trait RunningTool: Send {
    /// Lines received since the last call (stdout and stderr, in order of arrival).
    fn lines(&mut self) -> Vec<String>;
    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>>;
    fn kill(&mut self) -> std::io::Result<()>;
}

pub trait Runner: Send {
    fn spawn(&mut self, plan: &ToolPlan) -> std::io::Result<Box<dyn RunningTool>>;
}

/// Reads the progress lines of a tool.
pub trait ToolParser: Send {
    fn feed(&mut self, line: &str);
    fn progress(&self) -> Progress;
    fn finished(&self) -> bool;
    /// Last non-progress line: the error shown when the process fails.
    fn last_line(&self) -> Option<String>;
}

pub struct ToolTracker {
    plan: ToolPlan,
    runner: Box<dyn Runner>,
    running: Option<Box<dyn RunningTool>>,
    parser: Box<dyn ToolParser>,
    state: State,
}

impl ToolTracker {
    pub fn start(
        plan: ToolPlan,
        runner: Box<dyn Runner>,
        parser: Box<dyn ToolParser>,
    ) -> (Self, State) {
        let mut t = Self {
            plan,
            runner,
            running: None,
            parser,
            state: State::Queued,
        };
        t.spawn();
        let state = t.state.clone();
        (t, state)
    }

    fn spawn(&mut self) {
        match self.runner.spawn(&self.plan) {
            Ok(r) => {
                self.running = Some(r);
                self.state = State::Running;
            }
            Err(e) => {
                self.state = State::Failed {
                    reason: format!("starting {}: {e}", self.plan.program.display()),
                };
            }
        }
    }

    pub fn poll_at(&mut self, _now: i64) -> (State, Progress) {
        if let Some(running) = self.running.as_mut() {
            for line in running.lines() {
                self.parser.feed(&line);
            }
            match running.try_wait() {
                Ok(Some(status)) => {
                    // The last lines may have arrived between the read and the wait.
                    for line in running.lines() {
                        self.parser.feed(&line);
                    }
                    self.running = None;
                    self.state = if status.success() {
                        State::Done
                    } else {
                        let reason = self
                            .parser
                            .last_line()
                            .unwrap_or_else(|| format!("the tool exited with {status}"));
                        State::Failed { reason }
                    };
                }
                Ok(None) => self.state = State::Running,
                Err(e) => {
                    self.running = None;
                    self.state = State::Failed {
                        reason: e.to_string(),
                    };
                }
            }
        }
        (self.state.clone(), self.parser.progress())
    }

    /// Stops the process; the tool starts again where it stopped.
    pub fn pause(&mut self) {
        if let Some(mut r) = self.running.take() {
            let _ = r.kill();
        }
    }

    pub fn resume(&mut self) {
        if self.running.is_none() && !matches!(self.state, State::Done) {
            self.spawn();
        }
    }

    /// Stops the process and deletes the game's folder, only inside the library folder.
    pub fn cancel(&mut self) {
        self.pause();
        if let Some(dir) = &self.plan.game_dir {
            let inside = dir.parent() == Some(self.plan.library_dir.as_path())
                || dir.starts_with(&self.plan.library_dir) && dir != &self.plan.library_dir;
            if inside {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }
}

/// The real runner: one process, its stdout and stderr read on two threads.
pub struct RealRunner;

struct RealRunning {
    child: Child,
    lines: mpsc::Receiver<String>,
}

fn forward(stream: impl std::io::Read + Send + 'static, tx: mpsc::Sender<String>) {
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::BufReader::new(stream)
            .lines()
            .map_while(Result::ok)
        {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
}

impl RunningTool for RealRunning {
    fn lines(&mut self) -> Vec<String> {
        self.lines.try_iter().collect()
    }

    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }

    fn kill(&mut self) -> std::io::Result<()> {
        let _ = self.child.kill();
        let _ = self.child.wait();
        Ok(())
    }
}

impl Drop for RealRunning {
    fn drop(&mut self) {
        let _ = self.kill();
    }
}

impl Runner for RealRunner {
    fn spawn(&mut self, plan: &ToolPlan) -> std::io::Result<Box<dyn RunningTool>> {
        let mut c = Command::new(&plan.program);
        c.args(&plan.args)
            .envs(plan.env.iter().map(|(k, v)| (k, v)))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = c.spawn()?;
        let (tx, rx) = mpsc::channel();
        if let Some(out) = child.stdout.take() {
            forward(out, tx.clone());
        }
        if let Some(err) = child.stderr.take() {
            forward(err, tx);
        }
        Ok(Box::new(RealRunning { child, lines: rx }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FakeState {
        spawns: Vec<ToolPlan>,
        kills: usize,
        lines: VecDeque<String>,
        exit: Option<i32>,
    }

    struct FakeRunner(Arc<Mutex<FakeState>>);

    struct FakeRunning(Arc<Mutex<FakeState>>);

    impl RunningTool for FakeRunning {
        fn lines(&mut self) -> Vec<String> {
            self.0.lock().unwrap().lines.drain(..).collect()
        }

        fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
            Ok(self.0.lock().unwrap().exit.map(exit_status))
        }

        fn kill(&mut self) -> std::io::Result<()> {
            self.0.lock().unwrap().kills += 1;
            self.0.lock().unwrap().exit = Some(1);
            Ok(())
        }
    }

    #[cfg(windows)]
    fn exit_status(code: i32) -> std::process::ExitStatus {
        use std::os::windows::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(code as u32)
    }

    #[cfg(not(windows))]
    fn exit_status(code: i32) -> std::process::ExitStatus {
        use std::os::unix::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(code << 8)
    }

    impl Runner for FakeRunner {
        fn spawn(&mut self, plan: &ToolPlan) -> std::io::Result<Box<dyn RunningTool>> {
            self.0.lock().unwrap().spawns.push(plan.clone());
            Ok(Box::new(FakeRunning(self.0.clone())))
        }
    }

    fn plan(dir: &std::path::Path) -> ToolPlan {
        ToolPlan {
            program: PathBuf::from("legendary.exe"),
            args: vec!["install".into(), "Min".into()],
            env: vec![("LEGENDARY_CONFIG_PATH".into(), "cfg".into())],
            library_dir: dir.to_path_buf(),
            game_dir: Some(dir.join("Min")),
        }
    }

    fn tracker(dir: &std::path::Path) -> (ToolTracker, Arc<Mutex<FakeState>>) {
        let state = Arc::new(Mutex::new(FakeState::default()));
        let runner = Box::new(FakeRunner(state.clone()));
        let parser = Box::new(crate::legendary::LegendaryParser::default());
        let (t, _) = ToolTracker::start(plan(dir), runner, parser);
        (t, state)
    }

    #[test]
    fn progress_lines_then_a_successful_exit_is_done() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut t, state) = tracker(tmp.path());
        assert_eq!(state.lock().unwrap().spawns.len(), 1);
        for line in include_str!("../tests/fixtures/legendary/install.log").lines() {
            state.lock().unwrap().lines.push_back(line.to_string());
        }
        let (s, p) = t.poll_at(1);
        assert_eq!(s, State::Running);
        assert!(p.done > 0);
        state.lock().unwrap().exit = Some(0);
        let (s, _) = t.poll_at(2);
        assert_eq!(s, State::Done);
    }

    #[test]
    fn pause_stops_the_process_and_resume_starts_it_again() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut t, state) = tracker(tmp.path());
        t.pause();
        assert_eq!(state.lock().unwrap().kills, 1);
        t.resume();
        let spawns = state.lock().unwrap().spawns.clone();
        assert_eq!(spawns.len(), 2);
        assert_eq!(
            spawns[0], spawns[1],
            "the same arguments resume the install"
        );
        assert_eq!(
            spawns[1].env,
            vec![("LEGENDARY_CONFIG_PATH".to_string(), "cfg".to_string())]
        );
    }

    #[test]
    fn cancel_kills_and_deletes_only_the_game_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let library = tmp.path().join("Games");
        let game = library.join("Min");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("save.bin"), "x").unwrap();
        let sibling = library.join("Other");
        std::fs::create_dir_all(&sibling).unwrap();
        let (mut t, state) = tracker(&library);
        t.cancel();
        assert_eq!(state.lock().unwrap().kills, 1);
        assert!(!game.exists(), "the game's folder is gone");
        assert!(sibling.exists(), "nothing else is touched");
        assert!(library.exists());
    }

    #[test]
    fn cancel_never_deletes_outside_the_library() {
        let tmp = tempfile::tempdir().unwrap();
        let library = tmp.path().join("Games");
        let outside = tmp.path().join("Elsewhere");
        std::fs::create_dir_all(&library).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let state = Arc::new(Mutex::new(FakeState::default()));
        let mut p = plan(&library);
        p.game_dir = Some(outside.clone());
        let (mut t, _) = ToolTracker::start(
            p,
            Box::new(FakeRunner(state)),
            Box::new(crate::legendary::LegendaryParser::default()),
        );
        t.cancel();
        assert!(outside.exists(), "a folder outside the library is kept");
    }

    #[test]
    fn a_failed_process_reports_the_last_line() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut t, state) = tracker(tmp.path());
        state
            .lock()
            .unwrap()
            .lines
            .push_back("[CLI] ERROR: could not log in".into());
        state.lock().unwrap().exit = Some(1);
        let (s, _) = t.poll_at(1);
        assert!(matches!(s, State::Failed { reason } if reason.contains("could not log in")));
    }
}
