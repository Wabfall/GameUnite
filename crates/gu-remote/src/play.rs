//! The Remote launch plan: wake the host, ask it to play, stream, then end (R2 Task 9).

use gu_link::Status;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use ts_rs::TS;

/// How the refusal ends, after the running game's name; the client looks for it.
pub const ALREADY_RUNNING: &str = " is already running";

/// How long a sleeping host gets to answer after the magic packet.
pub const WAKE_TIMEOUT_S: u64 = 90;
/// A stream that ends sooner, with no game running on the host, did not connect.
pub const QUICK_EXIT_S: u64 = 5;
/// Pause between two questions to the host until its game runs; nothing is asked afterwards.
const RUNNING_POLL_MS: u64 = 2_000;
/// A PC that wakes up answers for its streamer first: GameUnite gets this long to answer too
/// before it is taken for closed.
const RESUME_S: u32 = 8;
/// How long GameUnite, closed on the host and started by the stream, gets to answer. Later the
/// player is doing something else in the stream: a game starting by itself would surprise.
const OPEN_WAIT_S: u64 = 180;

/// What the connecting card shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "step", rename_all = "camelCase")]
#[ts(export, rename = "RemoteStep")]
pub enum Step {
    Connecting,
    Waking,
    /// The play request was accepted.
    Starting,
    /// Moonlight is open.
    Streaming,
    /// The game runs on the host.
    Playing,
    Ended {
        #[ts(type = "number")]
        played_s: u64,
    },
    Cancelled,
    Failed {
        reason: String,
        fix: String,
    },
}

/// Why a game did not start on its host; the interface has a sentence for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RemoteTrouble {
    Asleep,
    /// This device is not on a network that leads to the host.
    Away,
    /// The streamer has no "GameUnite" app.
    NotReady,
    /// Sunshine or Apollo does not answer.
    NoStreamer,
    /// The host said no; the message is its reason.
    Refused,
    /// Another game runs on the host; the message is its name.
    Busy,
    /// This device has no Moonlight, nor Artemis.
    NoClient,
    NotStarted,
    /// Anything else; the message says it.
    Other,
}

/// What the launch error screen says of a game asked of a host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteProblem {
    pub trouble: RemoteTrouble,
    pub host: String,
    /// The application that streams here: "Moonlight" or "Artemis".
    pub client: String,
    /// The one the next try uses, when it is another.
    pub next: Option<String>,
}

/// Why the streaming application did not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartError {
    pub trouble: RemoteTrouble,
    pub detail: String,
}

impl From<String> for StartError {
    fn from(detail: String) -> Self {
        Self {
            trouble: RemoteTrouble::Other,
            detail,
        }
    }
}

/// A failure the player can act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFailure {
    pub trouble: RemoteTrouble,
    pub reason: String,
    pub fix: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Played(u64),
    Failed(RemoteFailure),
    Cancelled,
}

/// The host's link, as the state machine uses it.
pub trait RemoteLink {
    fn is_up(&self) -> bool;
    fn play(&self, game: &str) -> Result<(), String>;
    /// `None`: the host did not answer.
    fn status(&self) -> Option<Status>;
    /// Closes the game on the host, if it runs.
    fn quit(&self);

    /// Asked when nothing answers: this device is on a network that does not lead to the host
    /// (another house, mobile data without the VPN), where no magic packet can wake it.
    fn elsewhere(&self) -> bool {
        false
    }
}

/// Wake-on-LAN for the host's MAC addresses.
pub trait Waker {
    fn wake(&self) -> Result<(), String>;
}

/// Starts Moonlight for the host's "GameUnite" app.
pub trait Streamer {
    fn start(&self) -> Result<Box<dyn MoonlightStream>, StartError>;

    /// The host's streamer answers: the PC is awake, whether GameUnite is open there or not.
    fn answers(&self) -> bool {
        false
    }

    /// How the host's streamer knows the "GameUnite" app: its number, and its UUID on Apollo.
    /// Told before [`Streamer::start`].
    fn know_app(&self, id: Option<i64>, uuid: Option<&str>) {
        let _ = (id, uuid);
    }

    /// Makes Moonlight use the number the host's streamer gives the "GameUnite" app now;
    /// `true` when it had another. `expected`: the number the host announced, which saves
    /// asking when Moonlight has it already.
    fn refresh_app(&self, expected: Option<i64>) -> bool {
        let _ = expected;
        false
    }
}

pub trait MoonlightStream {
    fn exited(&mut self) -> bool;
    fn stop(&mut self);
}

/// Sleeps and tells the time; a fake clock in tests.
pub trait Clock {
    fn sleep(&self, d: Duration);
    fn now_ms(&self) -> u64;
}

/// Everything a launch needs; one value keeps the argument list readable.
pub struct RemoteRun<'a> {
    pub link: &'a dyn RemoteLink,
    pub waker: &'a dyn Waker,
    pub streamer: &'a dyn Streamer,
    pub clock: &'a dyn Clock,
    pub host_name: &'a str,
    /// The host's id of the game.
    pub game: &'a str,
    pub game_name: &'a str,
    pub cancel: &'a AtomicBool,
}

/// What was found at the host's address.
enum Reach {
    /// GameUnite answers.
    Open,
    /// Only the streamer does: the PC is awake and GameUnite is closed there.
    Closed,
    Cancelled,
    Failed(RemoteFailure),
}

/// Looks for the host, and wakes it when nothing answers.
fn reach(run: &RemoteRun<'_>, on_step: &mut dyn FnMut(&Step)) -> Reach {
    let RemoteRun {
        link,
        streamer,
        clock,
        host_name,
        ..
    } = run;
    if link.is_up() {
        return Reach::Open;
    }
    if streamer.answers() {
        // Asked twice: one slow answer does not mean closed.
        return if link.is_up() {
            Reach::Open
        } else {
            Reach::Closed
        };
    }
    if link.elsewhere() {
        // Sent all the same: after a new router, the PC of this very house looks out of reach,
        // and it is awake by the time the player tries again.
        let _ = run.waker.wake();
        return Reach::Failed(RemoteFailure {
            trouble: RemoteTrouble::Away,
            reason: format!("this device is not on the network of {host_name}"),
            fix: "Join the same network, or turn on the VPN that leads to it.".into(),
        });
    }
    on_step(&Step::Waking);
    if let Err(fix) = run.waker.wake() {
        return Reach::Failed(RemoteFailure {
            trouble: RemoteTrouble::Asleep,
            reason: format!("{host_name} could not be woken up"),
            fix,
        });
    }
    let since = clock.now_ms();
    let mut awake = 0;
    loop {
        if run.cancel.load(Ordering::SeqCst) {
            return Reach::Cancelled;
        }
        clock.sleep(Duration::from_secs(1));
        if link.is_up() {
            if awake == 0 {
                on_step(&Step::Connecting);
            }
            return Reach::Open;
        }
        awake = if streamer.answers() { awake + 1 } else { 0 };
        if awake == 1 {
            // It woke up; only GameUnite is still awaited.
            on_step(&Step::Connecting);
        }
        if awake >= RESUME_S {
            return Reach::Closed;
        }
        // While the PC answers in any way, it is no longer a question of waking it up.
        if awake == 0 && clock.now_ms().saturating_sub(since) >= WAKE_TIMEOUT_S * 1000 {
            return Reach::Failed(RemoteFailure {
                trouble: RemoteTrouble::Asleep,
                reason: format!("{host_name} did not wake up"),
                fix: "Check Wake-on-LAN in the BIOS (GameUnite turns it on for the \
                      Ethernet adapter); the PC must be asleep, not shut down, and on \
                      Ethernet. Away from home the packet does not reach it: see \
                      gameunite.app/remote."
                    .into(),
            });
        }
    }
}

/// The host said no. A host names the game it is busy with, in English whatever its language.
fn refusal(host_name: &str, game_name: &str, message: String) -> RemoteFailure {
    let reason = format!("{host_name} refused to start {game_name}");
    match message.strip_suffix(ALREADY_RUNNING) {
        Some(other) => RemoteFailure {
            trouble: RemoteTrouble::Busy,
            reason,
            fix: other.to_string(),
        },
        None => RemoteFailure {
            trouble: RemoteTrouble::Refused,
            reason,
            fix: message,
        },
    }
}

/// Runs the plan until the stream ends, fails or is cancelled.
///
/// The host's GameUnite is asked for the game, then Moonlight opens the streamer's "GameUnite"
/// app, where it starts. When GameUnite is closed there, the order is the other one: opening
/// that app starts GameUnite, which is then asked for the game and starts it in that stream.
pub fn run(run: RemoteRun<'_>, on_step: &mut dyn FnMut(&Step)) -> Outcome {
    on_step(&Step::Connecting);
    let open = match reach(&run, on_step) {
        Reach::Open => true,
        Reach::Closed => false,
        Reach::Cancelled => return cancelled(on_step),
        Reach::Failed(f) => return failed(f, on_step),
    };
    if run.cancel.load(Ordering::SeqCst) {
        return cancelled(on_step);
    }
    let (streamer, clock) = (run.streamer, run.clock);
    let mut play = Play {
        run,
        before: Status::default(),
        asked: false,
    };
    if let Err(f) = play.find_app(open) {
        return failed(f, on_step);
    }
    let mut retried = false;
    loop {
        on_step(&Step::Starting);
        let started = clock.now_ms();
        let stream = match play.open_stream(open) {
            Ok(s) => s,
            Err(f) => return failed(f, on_step),
        };
        on_step(&Step::Streaming);
        let ran = match play.follow(stream, started, on_step) {
            Ok(ran) => ran,
            Err(f) => return failed(f, on_step),
        };
        // Closed during the game, the time played counts all the same.
        if !ran && play.run.cancel.load(Ordering::SeqCst) {
            return cancelled(on_step);
        }
        let elapsed_s = clock.now_ms().saturating_sub(started) / 1000;
        if let Some(played_s) = play.played_s(ran, elapsed_s) {
            on_step(&Step::Ended { played_s });
            return Outcome::Played(played_s);
        }
        // Closing another session makes the streamer read its apps again: the number may have
        // changed since the first look.
        if !retried && streamer.refresh_app(None) {
            retried = true;
            continue;
        }
        play.quit();
        return failed(play.nothing_started(elapsed_s), on_step);
    }
}

/// A launch once the host was found.
struct Play<'a> {
    run: RemoteRun<'a>,
    /// What the host said before the game.
    before: Status,
    /// The host was asked for the game.
    asked: bool,
}

impl Play<'_> {
    /// Tells Moonlight where the streamer's "GameUnite" app is; `open`: GameUnite answers there.
    fn find_app(&mut self, open: bool) -> Result<(), RemoteFailure> {
        let RemoteRun {
            link,
            streamer,
            host_name,
            ..
        } = self.run;
        if !open {
            tracing::info!("{host_name} is awake with GameUnite closed: the stream opens it");
            // Nobody says the number of the app: Moonlight checks its own with the streamer.
            streamer.refresh_app(None);
            return Ok(());
        }
        self.before = link.status().unwrap_or_default();
        // Moonlight opens the streamer's "GameUnite" app: without it the stream would fail
        // after the game started, with nothing to tell why.
        if self.before.stream_app == Some(false) {
            let streamer = self.before.streamer.as_deref().unwrap_or("Apollo/Sunshine");
            return Err(RemoteFailure {
                trouble: RemoteTrouble::NotReady,
                reason: format!(
                    "{host_name} is not ready to stream: {streamer} has no GameUnite app"
                ),
                fix: format!(
                    "On {host_name}, open GameUnite › Settings › Share this PC › Prepare this PC for remote play."
                ),
            });
        }
        self.know_app();
        if self.before.stream_app_id.is_some() {
            streamer.refresh_app(self.before.stream_app_id);
        }
        Ok(())
    }

    fn know_app(&self) {
        let (id, uuid) = (
            self.before.stream_app_id,
            self.before.stream_app_uuid.as_deref(),
        );
        if id.is_some() || uuid.is_some() {
            self.run.streamer.know_app(id, uuid);
        }
    }

    fn ask(&mut self) -> Result<(), RemoteFailure> {
        let RemoteRun {
            link,
            host_name,
            game,
            game_name,
            ..
        } = self.run;
        link.play(game)
            .map_err(|e| refusal(host_name, game_name, e))?;
        self.asked = true;
        Ok(())
    }

    /// Takes the game back: left running, it would refuse the next launch, and the next stream
    /// opened there, even to look around, would start it.
    fn quit(&self) {
        if self.asked {
            self.run.link.quit();
        }
    }

    fn open_stream(&mut self, open: bool) -> Result<Box<dyn MoonlightStream>, RemoteFailure> {
        if open || self.asked {
            self.ask()?;
        }
        self.run.streamer.start().map_err(|e| {
            self.quit();
            RemoteFailure {
                trouble: e.trouble,
                reason: "Moonlight could not start".into(),
                fix: e.detail,
            }
        })
    }

    /// Until the stream ends: `true` when the game was seen running on the host. Moonlight stays
    /// open on its own error message: only the host knows whether the game began.
    fn follow(
        &mut self,
        mut stream: Box<dyn MoonlightStream>,
        started: u64,
        on_step: &mut dyn FnMut(&Step),
    ) -> Result<bool, RemoteFailure> {
        let RemoteRun {
            link,
            clock,
            cancel,
            ..
        } = self.run;
        let mut ran = false;
        let mut polled = started;
        while !stream.exited() {
            if cancel.load(Ordering::SeqCst) {
                stream.stop();
                self.quit();
                break;
            }
            clock.sleep(Duration::from_millis(200));
            if ran || clock.now_ms().saturating_sub(polled) < RUNNING_POLL_MS {
                continue;
            }
            if self.asked {
                ran = link.status().is_some_and(|s| s.running.is_some());
                if ran {
                    on_step(&Step::Playing);
                }
            } else if clock.now_ms().saturating_sub(started) < OPEN_WAIT_S * 1000 && link.is_up() {
                self.before = link.status().unwrap_or_default();
                self.know_app();
                if let Err(f) = self.ask() {
                    stream.stop();
                    return Err(f);
                }
            }
            polled = clock.now_ms();
        }
        Ok(ran)
    }

    /// How long the game lasted, `None` when it did not begin. `seen`: it was seen running.
    fn played_s(&self, seen: bool, elapsed_s: u64) -> Option<u64> {
        let after = self.run.link.status();
        let last = after
            .as_ref()
            .and_then(|s| s.last_session.clone())
            .filter(|last| self.before.last_session.as_ref() != Some(last));
        // A game nobody asked for is not this one.
        let ran = seen
            || self.asked
                && (last.is_some()
                    || match &after {
                        Some(s) => s.running.is_some(),
                        None => elapsed_s >= QUICK_EXIT_S,
                    });
        // Still running on the host: only the time spent here is known.
        ran.then(|| {
            last.filter(|_| after.is_some_and(|s| s.running.is_none()))
                .map_or(elapsed_s, |(_, s)| s)
        })
    }

    fn nothing_started(&self, elapsed_s: u64) -> RemoteFailure {
        let RemoteRun {
            host_name,
            game_name,
            ..
        } = self.run;
        let (reason, fix) = if elapsed_s < QUICK_EXIT_S {
            (
                "Moonlight could not connect".into(),
                "Pair this device in Moonlight first.".into(),
            )
        } else if !self.asked {
            (
                format!("GameUnite did not open on {host_name}"),
                format!("Open GameUnite on {host_name}, then start the game again."),
            )
        } else {
            (
                format!("{game_name} did not start on {host_name}"),
                format!(
                    "Moonlight closed before the game began. If a session is still open on \
                     {host_name}, close it in Moonlight, then start the game again."
                ),
            )
        };
        RemoteFailure {
            trouble: RemoteTrouble::NotStarted,
            reason,
            fix,
        }
    }
}

fn failed(f: RemoteFailure, on_step: &mut dyn FnMut(&Step)) -> Outcome {
    on_step(&Step::Failed {
        reason: f.reason.clone(),
        fix: f.fix.clone(),
    });
    Outcome::Failed(f)
}

fn cancelled(on_step: &mut dyn FnMut(&Step)) -> Outcome {
    on_step(&Step::Cancelled);
    Outcome::Cancelled
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::sync::Mutex;

    struct FakeLink {
        up_after: u32,
        calls: Mutex<u32>,
        played: RefCell<Vec<String>>,
        status: Status,
        /// The host's last session before this launch.
        earlier: Option<(String, u64)>,
        quits: Cell<u32>,
    }

    impl FakeLink {
        fn new(up_after: u32, status: Status) -> Self {
            Self {
                up_after,
                calls: Mutex::new(0),
                played: RefCell::new(Vec::new()),
                status,
                earlier: None,
                quits: Cell::new(0),
            }
        }
    }

    impl RemoteLink for FakeLink {
        fn is_up(&self) -> bool {
            let mut n = self.calls.lock().unwrap();
            *n += 1;
            *n > self.up_after
        }

        fn play(&self, game: &str) -> Result<(), String> {
            self.played.borrow_mut().push(game.into());
            Ok(())
        }

        /// The host's state before the game was asked for, then the one given to the test.
        fn status(&self) -> Option<Status> {
            let mut s = self.status.clone();
            if self.played.borrow().is_empty() {
                s.running = None;
                s.last_session = self.earlier.clone();
            }
            Some(s)
        }

        fn quit(&self) {
            self.quits.set(self.quits.get() + 1);
        }
    }

    struct FakeWaker(Cell<u32>);

    impl Waker for FakeWaker {
        fn wake(&self) -> Result<(), String> {
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }

    struct FakeStream {
        exited: bool,
        stopped: std::rc::Rc<Cell<bool>>,
    }

    impl MoonlightStream for FakeStream {
        fn exited(&mut self) -> bool {
            self.exited
        }

        fn stop(&mut self) {
            self.stopped.set(true);
        }
    }

    struct FakeStreamer {
        exits: bool,
        stopped: std::rc::Rc<Cell<bool>>,
    }

    impl Streamer for FakeStreamer {
        fn start(&self) -> Result<Box<dyn MoonlightStream>, StartError> {
            Ok(Box::new(FakeStream {
                exited: self.exits,
                stopped: self.stopped.clone(),
            }))
        }
    }

    struct FakeClock(Cell<u64>);

    impl Clock for FakeClock {
        fn sleep(&self, d: Duration) {
            self.0.set(self.0.get() + d.as_millis() as u64);
        }

        fn now_ms(&self) -> u64 {
            self.0.get()
        }
    }

    #[test]
    fn an_awake_host_connects_starts_and_streams() {
        let link = FakeLink::new(
            0,
            Status {
                running: None,
                session_started: None,
                last_session: Some(("7".into(), 42)),
                ..Status::default()
            },
        );
        let waker = FakeWaker(Cell::new(0));
        let streamer = FakeStreamer {
            exits: true,
            stopped: std::rc::Rc::new(Cell::new(false)),
        };
        let clock = FakeClock(Cell::new(0));
        let log = RefCell::new(Vec::new());
        let mut on_step = |s: &Step| log.borrow_mut().push(s.clone());
        let out = run(
            RemoteRun {
                link: &link,
                waker: &waker,
                streamer: &streamer,
                clock: &clock,
                host_name: "PC",
                game: "7",
                game_name: "Mario",
                cancel: &AtomicBool::new(false),
            },
            &mut on_step,
        );
        assert_eq!(out, Outcome::Played(42));
        let log = log.into_inner();
        assert_eq!(
            log.iter().map(step_name).collect::<Vec<_>>(),
            vec!["connecting", "starting", "streaming", "ended"]
        );
        assert_eq!(waker.0.get(), 0, "no magic packet for an awake host");
        assert_eq!(link.played.borrow().as_slice(), ["7"]);
        assert!(clock.now_ms() < 1000, "under a second of fake time");
    }

    #[test]
    fn a_sleeping_host_is_woken_and_probed_every_second() {
        let link = FakeLink::new(
            2,
            Status {
                running: None,
                session_started: None,
                last_session: Some(("7".into(), 10)),
                ..Status::default()
            },
        );
        let waker = FakeWaker(Cell::new(0));
        let streamer = FakeStreamer {
            exits: true,
            stopped: std::rc::Rc::new(Cell::new(false)),
        };
        let clock = FakeClock(Cell::new(0));
        let log = RefCell::new(Vec::new());
        let mut on_step = |s: &Step| log.borrow_mut().push(s.clone());
        let out = run(
            RemoteRun {
                link: &link,
                waker: &waker,
                streamer: &streamer,
                clock: &clock,
                host_name: "PC",
                game: "7",
                game_name: "Mario",
                cancel: &AtomicBool::new(false),
            },
            &mut on_step,
        );
        assert_eq!(out, Outcome::Played(10));
        assert_eq!(waker.0.get(), 1);
        let log = log.into_inner();
        assert_eq!(step_name(&log[1]), "waking");
        assert_eq!(clock.now_ms(), 2_000, "one probe per second");
    }

    #[test]
    fn a_host_that_never_wakes_fails_with_a_fix() {
        let link = FakeLink::new(1_000, Status::default());
        let waker = FakeWaker(Cell::new(0));
        let streamer = FakeStreamer {
            exits: true,
            stopped: std::rc::Rc::new(Cell::new(false)),
        };
        let clock = FakeClock(Cell::new(0));
        let mut none = |_: &Step| {};
        let out = run(
            RemoteRun {
                link: &link,
                waker: &waker,
                streamer: &streamer,
                clock: &clock,
                host_name: "Wabfall-PC",
                game: "7",
                game_name: "Mario",
                cancel: &AtomicBool::new(false),
            },
            &mut none,
        );
        let Outcome::Failed(f) = out else {
            panic!("expected a failure");
        };
        assert_eq!(f.reason, "Wabfall-PC did not wake up");
        assert!(f.fix.contains("Wake-on-LAN"));
    }

    #[test]
    fn a_quick_moonlight_exit_with_no_game_running_asks_to_pair_it() {
        let link = FakeLink::new(0, Status::default());
        let waker = FakeWaker(Cell::new(0));
        let streamer = FakeStreamer {
            exits: true,
            stopped: std::rc::Rc::new(Cell::new(false)),
        };
        let clock = FakeClock(Cell::new(0));
        let mut none = |_: &Step| {};
        let out = run(
            RemoteRun {
                link: &link,
                waker: &waker,
                streamer: &streamer,
                clock: &clock,
                host_name: "PC",
                game: "7",
                game_name: "Mario",
                cancel: &AtomicBool::new(false),
            },
            &mut none,
        );
        let Outcome::Failed(f) = out else {
            panic!("expected a failure");
        };
        assert_eq!(f.reason, "Moonlight could not connect");
        assert!(f.fix.contains("Pair this device in Moonlight"));
    }

    /// A stream of `closes_after` fake milliseconds; Moonlight remembers a wrong number for the
    /// app until `corrections` have been made.
    struct StaleStreamer<'a> {
        clock: &'a FakeClock,
        closes_after: u64,
        stale: Cell<bool>,
        asked: RefCell<Vec<Option<i64>>>,
        starts: Cell<u32>,
    }

    impl<'a> StaleStreamer<'a> {
        fn new(clock: &'a FakeClock, closes_after: u64, stale: bool) -> Self {
            Self {
                clock,
                closes_after,
                stale: Cell::new(stale),
                asked: RefCell::new(Vec::new()),
                starts: Cell::new(0),
            }
        }
    }

    impl Streamer for StaleStreamer<'_> {
        fn start(&self) -> Result<Box<dyn MoonlightStream>, StartError> {
            self.starts.set(self.starts.get() + 1);
            self.clock.0.set(self.clock.0.get() + self.closes_after);
            Ok(Box::new(FakeStream {
                exited: true,
                stopped: std::rc::Rc::new(Cell::new(false)),
            }))
        }

        fn refresh_app(&self, expected: Option<i64>) -> bool {
            self.asked.borrow_mut().push(expected);
            // The number seen before the launch is right: it changes when Moonlight closes the
            // other session.
            expected.is_none() && self.stale.replace(false)
        }
    }

    fn play_with(link: &FakeLink, streamer: &dyn Streamer, clock: &FakeClock) -> Outcome {
        run(
            RemoteRun {
                link,
                waker: &FakeWaker(Cell::new(0)),
                streamer,
                clock,
                host_name: "PC",
                game: "7",
                game_name: "Mario",
                cancel: &AtomicBool::new(false),
            },
            &mut |_: &Step| {},
        )
    }

    /// Moonlight's error message stayed open a minute: that is not a minute of play.
    #[test]
    fn a_game_that_never_began_is_not_counted_as_played() {
        let mut link = FakeLink::new(
            0,
            Status {
                last_session: Some(("Zelda".into(), 900)),
                ..Status::default()
            },
        );
        link.earlier = Some(("Zelda".into(), 900));
        let clock = FakeClock(Cell::new(0));
        let out = play_with(&link, &StaleStreamer::new(&clock, 60_000, false), &clock);
        let Outcome::Failed(f) = out else {
            panic!("expected a failure, got {out:?}");
        };
        assert_eq!(f.reason, "Mario did not start on PC");
        assert_eq!(link.played.borrow().len(), 1);
    }

    #[test]
    fn a_number_corrected_after_a_failure_starts_the_game_once_more() {
        let link = FakeLink::new(
            0,
            Status {
                stream_app_id: Some(5),
                ..Status::default()
            },
        );
        let clock = FakeClock(Cell::new(0));
        let streamer = StaleStreamer::new(&clock, 60_000, true);
        assert!(matches!(
            play_with(&link, &streamer, &clock),
            Outcome::Failed(_)
        ));
        assert_eq!(streamer.starts.get(), 2, "once more, not forever");
        assert_eq!(link.played.borrow().len(), 2, "the host is asked again");
        assert_eq!(*streamer.asked.borrow(), [Some(5), None]);
    }

    /// Asked to close `after` fake milliseconds.
    struct ClosingClock<'a> {
        now: Cell<u64>,
        after: u64,
        cancel: &'a AtomicBool,
    }

    impl Clock for ClosingClock<'_> {
        fn sleep(&self, d: Duration) {
            self.now.set(self.now.get() + d.as_millis() as u64);
            if self.now.get() >= self.after {
                self.cancel.store(true, Ordering::SeqCst);
            }
        }

        fn now_ms(&self) -> u64 {
            self.now.get()
        }
    }

    fn close_after(ms: u64) -> (Outcome, Vec<&'static str>, u32, bool) {
        let link = FakeLink::new(
            0,
            Status {
                running: Some("Mario".into()),
                ..Status::default()
            },
        );
        let stopped = std::rc::Rc::new(Cell::new(false));
        let streamer = FakeStreamer {
            exits: false,
            stopped: stopped.clone(),
        };
        let cancel = AtomicBool::new(false);
        let clock = ClosingClock {
            now: Cell::new(0),
            after: ms,
            cancel: &cancel,
        };
        let mut steps = Vec::new();
        let out = run(
            RemoteRun {
                link: &link,
                waker: &FakeWaker(Cell::new(0)),
                streamer: &streamer,
                clock: &clock,
                host_name: "PC",
                game: "7",
                game_name: "Mario",
                cancel: &cancel,
            },
            &mut |s: &Step| steps.push(step_name(s)),
        );
        (out, steps, link.quits.get(), stopped.get())
    }

    #[test]
    fn closing_the_game_here_closes_it_on_the_host_and_keeps_its_time() {
        let (out, steps, quits, stopped) = close_after(60_000);
        assert_eq!(out, Outcome::Played(60));
        assert_eq!(
            steps,
            ["connecting", "starting", "streaming", "playing", "ended"]
        );
        assert_eq!((quits, stopped), (1, true));
    }

    #[test]
    fn cancelling_before_the_game_runs_is_not_a_session() {
        let (out, steps, quits, stopped) = close_after(1_000);
        assert_eq!(out, Outcome::Cancelled);
        assert_eq!(steps, ["connecting", "starting", "streaming", "cancelled"]);
        assert_eq!((quits, stopped), (1, true));
    }

    #[test]
    fn a_game_left_running_counts_the_time_of_the_stream() {
        let mut link = FakeLink::new(
            0,
            Status {
                running: Some("Mario".into()),
                last_session: Some(("Zelda".into(), 900)),
                ..Status::default()
            },
        );
        link.earlier = Some(("Zelda".into(), 900));
        let clock = FakeClock(Cell::new(0));
        let out = play_with(&link, &StaleStreamer::new(&clock, 30_000, false), &clock);
        assert_eq!(out, Outcome::Played(30));
    }

    #[test]
    fn cancelling_while_waking_stops_before_starting() {
        let link = FakeLink::new(100, Status::default());
        let waker = FakeWaker(Cell::new(0));
        let stopped = std::rc::Rc::new(Cell::new(false));
        let streamer = FakeStreamer {
            exits: false,
            stopped: stopped.clone(),
        };
        let clock = FakeClock(Cell::new(0));
        let cancel = AtomicBool::new(true);
        let log = RefCell::new(Vec::new());
        let mut on_step = |s: &Step| log.borrow_mut().push(s.clone());
        let out = run(
            RemoteRun {
                link: &link,
                waker: &waker,
                streamer: &streamer,
                clock: &clock,
                host_name: "PC",
                game: "7",
                game_name: "Mario",
                cancel: &cancel,
            },
            &mut on_step,
        );
        assert_eq!(out, Outcome::Cancelled);
        assert!(link.played.borrow().is_empty());
        assert!(!stopped.get());
        assert_eq!(step_name(log.borrow().last().unwrap()), "cancelled");
    }

    fn step_name(s: &Step) -> &'static str {
        match s {
            Step::Connecting => "connecting",
            Step::Waking => "waking",
            Step::Starting => "starting",
            Step::Streaming => "streaming",
            Step::Playing => "playing",
            Step::Ended { .. } => "ended",
            Step::Cancelled => "cancelled",
            Step::Failed { .. } => "failed",
        }
    }

    #[test]
    fn a_host_without_the_streamer_app_fails_before_starting_the_game() {
        let link = FakeLink::new(
            0,
            Status {
                streamer: Some("Sunshine".into()),
                stream_app: Some(false),
                ..Status::default()
            },
        );
        let waker = FakeWaker(Cell::new(0));
        let stopped = std::rc::Rc::new(Cell::new(false));
        let streamer = FakeStreamer {
            exits: true,
            stopped,
        };
        let clock = FakeClock(Cell::new(0));
        let log = RefCell::new(Vec::new());
        let mut on_step = |s: &Step| log.borrow_mut().push(s.clone());
        let out = run(
            RemoteRun {
                link: &link,
                waker: &waker,
                streamer: &streamer,
                clock: &clock,
                host_name: "PC",
                game: "7",
                game_name: "Mario",
                cancel: &AtomicBool::new(false),
            },
            &mut on_step,
        );
        let Outcome::Failed(f) = out else {
            panic!("expected a failure, got {out:?}");
        };
        assert!(
            f.reason.contains("Sunshine has no GameUnite app"),
            "{}",
            f.reason
        );
        assert!(f.fix.contains("Prepare this PC for remote play"));
        assert!(link.played.borrow().is_empty(), "the game is not started");
        assert_eq!(
            log.into_inner().iter().map(step_name).collect::<Vec<_>>(),
            vec!["connecting", "failed"]
        );
    }
}
