//! Every state a PC of the house can be in when a game is asked of it: the real launch plan and
//! the real waiting request, against a PC, its streamer and Moonlight played by [`House`].

use gu_app::remote_host::{ensure_idle, PendingPlays};
use gu_app::remote_play::{
    run, Clock, MoonlightStream, Outcome, RemoteLink, RemoteRun, RemoteTrouble, StartError, Step,
    Streamer, Waker,
};
use gu_link::Status;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const MARIO: &str = "7";
const GAME_S: u64 = 60;
/// What GameUnite takes to open, and a game to start.
const OPENS_S: u64 = 6;

/// The streamer's session, live or left paused.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Session {
    None,
    GameUnite,
    Desktop,
}

/// What the player answers when Moonlight asks to quit another application.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Quit {
    Yes,
    No,
}

struct House {
    now: Cell<u64>,
    /// When the PC is on the network; `None`: only the magic packet brings it.
    awake: Cell<Option<u64>>,
    wakes: bool,
    woken: Cell<u32>,
    streamer: bool,
    /// This device is in another house: nothing sent reaches the PC.
    elsewhere: Cell<bool>,
    /// When GameUnite answers there.
    open: Cell<Option<u64>>,
    /// The stream can open it (`false`: no user has logged in).
    can_open: bool,
    shares: bool,
    session: Cell<Session>,
    quit: Quit,
    paired: bool,
    pending: PendingPlays,
    /// The running game and when it ends.
    running: RefCell<Option<(String, u64)>>,
    last: RefCell<Option<(String, u64)>>,
    /// The network drops the stream this long after it began.
    cut_after: Option<u64>,
    stream: Cell<Option<u64>>,
    /// Moonlight closes at that time.
    closes: Cell<Option<u64>>,
    cancel_at: Option<u64>,
    cancel: AtomicBool,
}

impl House {
    /// A PC with GameUnite open, and nothing going on.
    fn new() -> Self {
        Self {
            now: Cell::new(1_000_000),
            awake: Cell::new(Some(0)),
            wakes: true,
            woken: Cell::new(0),
            streamer: true,
            elsewhere: Cell::new(false),
            open: Cell::new(Some(0)),
            can_open: true,
            shares: true,
            session: Cell::new(Session::None),
            quit: Quit::Yes,
            paired: true,
            pending: PendingPlays::default(),
            running: RefCell::new(None),
            last: RefCell::new(None),
            cut_after: None,
            stream: Cell::new(None),
            closes: Cell::new(None),
            cancel_at: None,
            cancel: AtomicBool::new(false),
        }
    }

    fn closed() -> Self {
        let house = Self::new();
        house.open.set(None);
        house
    }

    fn asleep() -> Self {
        let house = Self::new();
        house.awake.set(None);
        house
    }

    fn secs(&self) -> i64 {
        (self.now.get() / 1000) as i64
    }

    fn awake(&self) -> bool {
        self.awake.get().is_some_and(|t| self.now.get() >= t)
    }

    fn is_open(&self) -> bool {
        self.awake() && self.open.get().is_some_and(|t| self.now.get() >= t)
    }

    /// One moment on the PC.
    fn live(&self) {
        let now = self.now.get();
        let ended = self
            .running
            .borrow()
            .as_ref()
            .filter(|(_, end)| now >= *end)
            .cloned();
        if let Some((game, _)) = ended {
            *self.running.borrow_mut() = None;
            *self.last.borrow_mut() = Some((game, GAME_S));
            self.pending.clear();
            // The session's program ends with the game, and the streamer ends the stream.
            self.session.set(Session::None);
            self.closes.set(Some(now));
        }
        let streams = self.session.get() == Session::GameUnite && self.stream.get().is_some();
        if streams && self.is_open() && self.running.borrow().is_none() {
            if let Some(p) = self.pending.take_pending(self.secs()) {
                *self.running.borrow_mut() = Some((p.game, now + GAME_S * 1000));
            }
        }
        if self.cancel_at.is_some_and(|t| now >= 1_000_000 + t) {
            self.cancel.store(true, Ordering::SeqCst);
        }
    }

    fn play(self: &Rc<Self>) -> (Outcome, Vec<&'static str>) {
        let mut steps = Vec::new();
        let out = run(
            RemoteRun {
                link: self.as_ref(),
                waker: self.as_ref(),
                streamer: &Opener(self.clone()),
                clock: self.as_ref(),
                host_name: "PC",
                game: MARIO,
                game_name: "Mario",
                cancel: &self.cancel,
            },
            &mut |s: &Step| {
                steps.push(match s {
                    Step::Connecting => "connecting",
                    Step::Waking => "waking",
                    Step::Starting => "starting",
                    Step::Streaming => "streaming",
                    Step::Playing => "playing",
                    Step::Ended { .. } => "ended",
                    Step::Cancelled => "cancelled",
                    Step::Failed { .. } => "failed",
                })
            },
        );
        (out, steps)
    }

    #[track_caller]
    fn plays(self: &Rc<Self>) {
        let (out, steps) = self.play();
        assert_eq!(out, Outcome::Played(GAME_S), "{steps:?}");
        assert_eq!(steps.last(), Some(&"ended"));
        assert!(steps.contains(&"playing"), "{steps:?}");
        self.leaves_nothing();
    }

    #[track_caller]
    fn fails(self: &Rc<Self>, trouble: RemoteTrouble) -> (String, String) {
        let (out, _) = self.play();
        let Outcome::Failed(f) = out else {
            panic!("expected {trouble:?}, got {out:?}");
        };
        assert_eq!(f.trouble, trouble, "{f:?}");
        self.leaves_nothing();
        (f.reason, f.fix)
    }

    /// A request left behind would start the game in the next stream, whoever opens it.
    #[track_caller]
    fn leaves_nothing(&self) {
        assert_eq!(self.pending.peek(), None);
    }
}

impl RemoteLink for House {
    fn is_up(&self) -> bool {
        self.is_open() && self.shares
    }

    fn play(&self, game: &str) -> Result<(), String> {
        if !RemoteLink::is_up(self) {
            return Err("no answer".into());
        }
        let running = self.running.borrow();
        ensure_idle(running.as_ref().map(|(g, _)| (g.as_str(), "Zelda")), game)?;
        self.pending.request(game, self.secs());
        Ok(())
    }

    fn status(&self) -> Option<Status> {
        RemoteLink::is_up(self).then(|| Status {
            running: self.running.borrow().as_ref().map(|(g, _)| g.clone()),
            last_session: self.last.borrow().clone(),
            stream_app: Some(true),
            ..Status::default()
        })
    }

    fn quit(&self) {
        self.pending.clear();
        *self.running.borrow_mut() = None;
    }

    fn elsewhere(&self) -> bool {
        self.elsewhere.get()
    }
}

impl Waker for House {
    fn wake(&self) -> Result<(), String> {
        self.woken.set(self.woken.get() + 1);
        if self.wakes {
            self.awake.set(Some(self.now.get() + 20_000));
        }
        Ok(())
    }
}

impl Clock for House {
    fn sleep(&self, d: Duration) {
        self.now.set(self.now.get() + d.as_millis() as u64);
        self.live();
    }

    fn now_ms(&self) -> u64 {
        self.now.get()
    }
}

/// Moonlight, or Artemis.
struct Opener(Rc<House>);

impl Streamer for Opener {
    fn start(&self) -> Result<Box<dyn MoonlightStream>, StartError> {
        let h = &self.0;
        let now = h.now.get();
        h.closes.set(None);
        if !h.awake() || !h.streamer {
            return Err(StartError {
                trouble: RemoteTrouble::NoStreamer,
                detail: "no answer".into(),
            });
        }
        if !h.paired || (h.session.get() == Session::Desktop && h.quit == Quit::No) {
            // Its message stays on screen until the player closes it.
            h.closes.set(Some(now + 10_000));
        } else {
            h.session.set(Session::GameUnite);
            h.stream.set(Some(now));
            if !h.is_open() && h.can_open {
                h.open.set(Some(now + OPENS_S * 1000));
            }
            if let Some(ms) = h.cut_after {
                h.closes.set(Some(now + ms));
            } else if !h.can_open {
                h.closes.set(Some(now + 45_000));
            }
        }
        Ok(Box::new(Window(h.clone())))
    }

    fn answers(&self) -> bool {
        self.0.awake() && self.0.streamer
    }
}

struct Window(Rc<House>);

impl MoonlightStream for Window {
    fn exited(&mut self) -> bool {
        let h = &self.0;
        let over = h.closes.get().is_some_and(|t| h.now.get() >= t);
        if over {
            h.stream.set(None);
        }
        over
    }

    fn stop(&mut self) {
        self.0.stream.set(None);
    }
}

#[test]
fn gameunite_open_on_the_pc() {
    let h = Rc::new(House::new());
    h.plays();
    assert_eq!(h.woken.get(), 0);
}

/// The PC is awake: no magic packet, and nothing to do there.
#[test]
fn gameunite_closed_on_the_pc() {
    let h = Rc::new(House::closed());
    h.plays();
    assert_eq!(h.woken.get(), 0);
    let (_, steps) = Rc::new(House::closed()).play();
    assert_eq!(
        steps,
        ["connecting", "starting", "streaming", "playing", "ended"]
    );
}

#[test]
fn a_sleeping_pc_with_gameunite_open() {
    let h = Rc::new(House::asleep());
    h.plays();
    assert_eq!(h.woken.get(), 1);
}

#[test]
fn a_sleeping_pc_with_gameunite_closed() {
    let house = House::asleep();
    house.open.set(None);
    let h = Rc::new(house);
    h.plays();
    assert_eq!(h.woken.get(), 1);
}

#[test]
fn a_pc_that_does_not_wake_up() {
    let mut house = House::asleep();
    house.wakes = false;
    let (reason, _) = Rc::new(house).fails(RemoteTrouble::Asleep);
    assert_eq!(reason, "PC did not wake up");
}

/// Another house, or a VPN that is off: said at once, not after the time a PC takes to wake up.
#[test]
fn this_device_is_on_another_network() {
    let mut house = House::asleep();
    house.wakes = false;
    house.elsewhere.set(true);
    let start = house.now.get();
    let h = Rc::new(house);
    let (out, steps) = h.play();
    let Outcome::Failed(f) = out else {
        panic!("{out:?}");
    };
    assert_eq!(f.trouble, RemoteTrouble::Away);
    assert_eq!(
        steps,
        ["connecting", "failed"],
        "never said to be waking up"
    );
    assert_eq!(h.now.get(), start, "no waiting");
}

/// A new router at home looks like another house: the PC is woken all the same.
#[test]
fn the_wrong_house_wakes_the_pc_for_the_next_try() {
    let house = House::asleep();
    house.elsewhere.set(true);
    let h = Rc::new(house);
    h.fails(RemoteTrouble::Away);
    h.sleep(Duration::from_secs(25));
    h.plays();
    assert_eq!(h.woken.get(), 1);
}

/// The steps say what is true: no connection before the PC answers.
#[test]
fn waking_up_comes_before_the_connection() {
    let (_, steps) = Rc::new(House::asleep()).play();
    assert_eq!(
        steps,
        [
            "connecting",
            "waking",
            "connecting",
            "starting",
            "streaming",
            "playing",
            "ended"
        ]
    );
    let house = House::asleep();
    house.open.set(None);
    let (_, steps) = Rc::new(house).play();
    assert_eq!(
        steps[..4],
        ["connecting", "waking", "connecting", "starting"]
    );
}

/// Left by this device or by another one: the same session either way.
#[test]
fn a_gameunite_session_left_paused() {
    let house = House::new();
    house.session.set(Session::GameUnite);
    Rc::new(house).plays();
}

/// GameUnite was closed on the PC while its session was paused.
#[test]
fn a_gameunite_session_left_paused_with_gameunite_closed_since() {
    let house = House::closed();
    house.session.set(Session::GameUnite);
    Rc::new(house).plays();
}

#[test]
fn another_application_is_streamed_and_the_player_quits_it() {
    for house in [House::new(), House::closed()] {
        house.session.set(Session::Desktop);
        Rc::new(house).plays();
    }
}

#[test]
fn another_application_is_streamed_and_the_player_keeps_it() {
    for mut house in [House::new(), House::closed()] {
        house.session.set(Session::Desktop);
        house.quit = Quit::No;
        let h = Rc::new(house);
        h.fails(RemoteTrouble::NotStarted);
        assert_eq!(h.session.get(), Session::Desktop, "left as it was");
    }
}

/// The stream was cut, the game went on: asking for it again goes back to it.
#[test]
fn the_same_game_runs_already() {
    let house = House::new();
    house.session.set(Session::GameUnite);
    let end = house.now.get() + GAME_S * 1000;
    *house.running.borrow_mut() = Some((MARIO.into(), end));
    Rc::new(house).plays();
}

#[test]
fn another_game_runs_already() {
    let house = House::new();
    house.session.set(Session::GameUnite);
    *house.running.borrow_mut() = Some(("8".into(), u64::MAX));
    let h = Rc::new(house);
    let (_, name) = h.fails(RemoteTrouble::Busy);
    assert_eq!(name, "Zelda");
    assert!(h.running.borrow().is_some(), "its progress is safe");
    assert_eq!(h.stream.get(), None, "nothing is opened");
}

#[test]
fn moonlight_is_not_paired() {
    for mut house in [House::new(), House::closed()] {
        house.paired = false;
        Rc::new(house).fails(RemoteTrouble::NotStarted);
    }
}

#[test]
fn no_streamer_answers() {
    let mut house = House::new();
    house.streamer = false;
    Rc::new(house).fails(RemoteTrouble::NoStreamer);
}

/// Nobody has logged in, or the PC no longer shares its games: GameUnite cannot answer.
#[test]
fn gameunite_cannot_open_on_the_pc() {
    let mut house = House::closed();
    house.can_open = false;
    let (reason, _) = Rc::new(house).fails(RemoteTrouble::NotStarted);
    assert_eq!(reason, "GameUnite did not open on PC");

    let mut house = House::closed();
    house.shares = false;
    house.cut_after = Some(600_000);
    let (reason, _) = Rc::new(house).fails(RemoteTrouble::NotStarted);
    assert_eq!(reason, "GameUnite did not open on PC");
}

/// The time spent here counts, and the game is still there to go back to.
#[test]
fn the_network_cuts_the_stream_during_the_game() {
    for mut house in [House::new(), House::closed()] {
        house.cut_after = Some(30_000);
        let h = Rc::new(house);
        let (out, _) = h.play();
        assert_eq!(out, Outcome::Played(30));
        assert!(h.running.borrow().is_some());
    }
}

#[test]
fn cancelled_at_any_moment() {
    for ms in [500, 3_000, 7_000, 9_000, 20_000, 40_000] {
        for mut house in [House::new(), House::closed(), House::asleep()] {
            house.cancel_at = Some(ms);
            let h = Rc::new(house);
            let (out, _) = h.play();
            assert!(!matches!(out, Outcome::Failed(_)), "{ms}: {out:?}");
            assert!(h.running.borrow().is_none(), "{ms}: closed there too");
            assert_eq!(h.stream.get(), None, "{ms}");
            h.leaves_nothing();
        }
    }
}

/// Before anything was asked of the PC, closing here must not close what someone plays there.
#[test]
fn cancelling_leaves_a_game_that_is_not_ours() {
    let mut house = House::closed();
    house.shares = false;
    house.cancel_at = Some(5_000);
    *house.running.borrow_mut() = Some(("8".into(), u64::MAX));
    let h = Rc::new(house);
    assert_eq!(h.play().0, Outcome::Cancelled);
    assert!(h.running.borrow().is_some());
}

/// One after the other, as in an evening.
#[test]
fn a_second_game_after_the_first() {
    let h = Rc::new(House::closed());
    h.plays();
    h.plays();
}
