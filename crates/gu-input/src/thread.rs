//! The gamepad thread: polls the pads (`source`) at 60 Hz and reports commands. Its configuration (profiles,
//! exit buttons) changes while it runs; in capture mode it reports raw buttons instead.

#[cfg(test)]
use crate::source::Pad;
use crate::source::{self, PadEvent, Source};
use crate::{
    Btn, ExitCombo, InputConfig, Nav, PadKind, Profile, Repeater, SoloButtons, REMAP_BUTTONS,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    Nav(Nav),
    PadChanged {
        kind: PadKind,
        name: String,
        connected: bool,
    },
    /// The exit buttons pressed together twice: leave the running game. Sent whatever window
    /// has the focus.
    ExitCombo,
    /// The exit buttons pressed together once: again within 3 s to leave the game.
    ExitArmed,
    /// Capture mode: a remappable button was pressed.
    Button {
        btn: Btn,
        kind: PadKind,
    },
}

const STICK: f32 = 0.6;

/// Changes the running thread.
#[derive(Debug, Clone)]
pub struct InputHandle {
    config: Arc<RwLock<InputConfig>>,
    capture: Arc<AtomicBool>,
    idle: Arc<AtomicBool>,
}

impl InputHandle {
    /// While a game runs: the thread polls at 20 Hz instead of 60 (the exit combo still works).
    pub fn set_idle(&self, on: bool) {
        self.idle.store(on, Ordering::SeqCst);
    }

    pub fn set_config(&self, c: InputConfig) {
        *self.config.write().unwrap_or_else(|e| e.into_inner()) = c;
    }

    /// While on: no navigation, every remappable button pressed is reported as `Button`.
    pub fn set_capture(&self, on: bool) {
        self.capture.store(on, Ordering::SeqCst);
    }
}

/// What one pad means this frame.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Frame {
    pub navs: Vec<Nav>,
    /// A button of Surprise me / of Menu is held (they act on release, alone).
    pub select: bool,
    pub menu: bool,
}

pub(crate) fn frame(held: &[Btn], stick: &[Nav], profile: &Profile) -> Frame {
    let mut f = Frame::default();
    for &b in held {
        match b.direction().or_else(|| profile.nav(b)) {
            Some(Nav::Select) => f.select = true,
            Some(Nav::Menu) => f.menu = true,
            Some(n) if !f.navs.contains(&n) => f.navs.push(n),
            _ => {}
        }
    }
    for &n in stick {
        if !f.navs.contains(&n) {
            f.navs.push(n);
        }
    }
    f
}

/// Directions held by sticks or hats (gilrs: Y positive upwards), each direction once.
pub(crate) fn stick_navs(axes: &[(f32, f32)]) -> Vec<Nav> {
    let mut out = Vec::new();
    for &(x, y) in axes {
        for (on, n) in [
            (x < -STICK, Nav::Left),
            (x > STICK, Nav::Right),
            (y > STICK, Nav::Up),
            (y < -STICK, Nav::Down),
        ] {
            if on && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// Starts the thread. Without gamepad support (gilrs fails to start), the thread ends at once
/// and the handle changes nothing.
///
/// `extra_mappings`: lines of an SDL `gamecontrollerdb.txt` added to the ones built into gilrs
/// (and to `SDL_GAMECONTROLLERCONFIG`), for pads no database knows yet.
pub fn spawn(
    config: InputConfig,
    extra_mappings: Option<String>,
    on_event: impl Fn(InputEvent) + Send + 'static,
) -> std::io::Result<InputHandle> {
    let handle = InputHandle {
        config: Arc::new(RwLock::new(config)),
        capture: Arc::new(AtomicBool::new(false)),
        idle: Arc::new(AtomicBool::new(false)),
    };
    let h = handle.clone();
    std::thread::Builder::new()
        .name("gamepads".into())
        .spawn(move || run(h, extra_mappings, on_event))?;
    Ok(handle)
}

fn run(h: InputHandle, extra_mappings: Option<String>, on_event: impl Fn(InputEvent)) {
    let Some(source) = source::open(extra_mappings.as_deref()) else {
        return;
    };
    let mut pump = Pump::new(source);
    loop {
        pump.step(&h, &on_event);
        let idle = h.idle.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(if idle { 50 } else { 16 }));
    }
}

/// One frame at a time: what the thread does, apart from sleeping (tests drive it).
pub(crate) struct Pump {
    source: Box<dyn Source>,
    repeater: Repeater,
    combos: HashMap<usize, ExitCombo>,
    solos: HashMap<usize, SoloButtons>,
    before: HashMap<usize, Vec<Btn>>,
    /// Kind and name of each connected pad, still known when it leaves.
    known: HashMap<usize, (PadKind, String)>,
    events: Vec<PadEvent>,
}

impl Pump {
    pub(crate) fn new(source: Box<dyn Source>) -> Self {
        Pump {
            source,
            repeater: Repeater::new(),
            combos: HashMap::new(),
            solos: HashMap::new(),
            before: HashMap::new(),
            known: HashMap::new(),
            events: Vec::new(),
        }
    }

    pub(crate) fn step(&mut self, h: &InputHandle, on_event: &impl Fn(InputEvent)) {
        self.source.poll(&mut self.events);
        for ev in std::mem::take(&mut self.events) {
            match ev {
                // The exit combo follows each button event, with the buttons of that moment.
                PadEvent::Buttons { id, held } => {
                    let exit = h.config.read().unwrap_or_else(|e| e.into_inner()).exit;
                    let shoulder = [Btn::Lb, Btn::Rb]
                        .into_iter()
                        .any(|b| !exit.contains(&b) && held.contains(&b));
                    let combo = self.combos.entry(id).or_default();
                    let before = combo.armed_since();
                    if combo.update(
                        held.contains(&exit[0]),
                        held.contains(&exit[1]),
                        shoulder,
                        Instant::now(),
                    ) {
                        on_event(InputEvent::ExitCombo);
                    } else if combo.armed_since().is_some() && combo.armed_since() != before {
                        on_event(InputEvent::ExitArmed);
                    }
                }
                PadEvent::Connected { id, kind, name } => {
                    self.known.insert(id, (kind, name.clone()));
                    on_event(InputEvent::PadChanged {
                        kind,
                        name,
                        connected: true,
                    });
                }
                PadEvent::Disconnected { id } => {
                    self.repeater.forget(id);
                    self.combos.remove(&id);
                    self.solos.remove(&id);
                    self.before.remove(&id);
                    let (kind, name) = self
                        .known
                        .remove(&id)
                        .unwrap_or((PadKind::Generic, String::new()));
                    on_event(InputEvent::PadChanged {
                        kind,
                        name,
                        connected: false,
                    });
                    let pads = self.source.pads();
                    // Another pad is still there: the glyphs follow it instead of disappearing.
                    if let Some(other) = pads.iter().find(|p| p.id != id) {
                        on_event(InputEvent::PadChanged {
                            kind: other.kind,
                            name: other.name.clone(),
                            connected: true,
                        });
                    }
                }
            }
        }
        let cfg = h.config.read().unwrap_or_else(|e| e.into_inner()).clone();
        let capture = h.capture.load(Ordering::SeqCst);
        let now = Instant::now();
        for pad in self.source.pads() {
            let (id, kind, held) = (pad.id, pad.kind, pad.held);
            let prev = self.before.insert(id, held.clone()).unwrap_or_default();
            if capture {
                for &btn in held
                    .iter()
                    .filter(|b| !prev.contains(b) && REMAP_BUTTONS.contains(b))
                {
                    on_event(InputEvent::Button { btn, kind });
                }
                let _ = self.repeater.update(id, &[], now);
                self.solos.remove(&id);
                continue;
            }
            // The left stick, and the D-pad of pads that report it as a hat (axes, no DPad
            // buttons: many DirectInput and cheap USB pads, some GameCube adapters).
            let stick = stick_navs(&[pad.stick, pad.hat]);
            let f = frame(&held, &stick, cfg.profile(kind));
            let solo = self.solos.entry(id).or_default();
            if let Some(nav) = solo.update(f.select, f.menu, !f.navs.is_empty()) {
                on_event(InputEvent::Nav(nav));
            }
            for nav in self.repeater.update(id, &f.navs, now) {
                on_event(InputEvent::Nav(nav));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Profile;

    use crate::source::fake::{pad, Fake};
    use std::cell::RefCell;

    fn handle() -> InputHandle {
        InputHandle {
            config: Arc::new(RwLock::new(InputConfig::default())),
            capture: Arc::new(AtomicBool::new(false)),
            idle: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Runs one frame of a pump over `fake`, returns what it reported.
    fn step(pump: &mut Pump, h: &InputHandle) -> Vec<InputEvent> {
        let got = RefCell::new(Vec::new());
        pump.step(h, &|e| got.borrow_mut().push(e));
        got.into_inner()
    }

    #[test]
    fn a_pad_from_any_source_navigates() {
        let fake = Fake {
            events: vec![PadEvent::Connected {
                id: 1 << 20,
                kind: PadKind::Xbox,
                name: "Controller".into(),
            }],
            pads: vec![pad(1 << 20, &[Btn::South])],
        };
        let mut pump = Pump::new(Box::new(fake));
        let got = step(&mut pump, &handle());
        assert_eq!(
            got,
            [
                InputEvent::PadChanged {
                    kind: PadKind::Xbox,
                    name: "Controller".into(),
                    connected: true
                },
                InputEvent::Nav(Nav::Accept)
            ]
        );
    }

    #[test]
    fn the_exit_combo_follows_button_events_and_fires_on_release() {
        let both = vec![Btn::Select, Btn::Start];
        let fake = Fake {
            events: vec![
                PadEvent::Buttons {
                    id: 7,
                    held: both.clone(),
                },
                PadEvent::Buttons {
                    id: 7,
                    held: vec![],
                },
                PadEvent::Buttons { id: 7, held: both },
                PadEvent::Buttons {
                    id: 7,
                    held: vec![],
                },
            ],
            pads: vec![],
        };
        let mut pump = Pump::new(Box::new(fake));
        let got = step(&mut pump, &handle());
        assert_eq!(got, [InputEvent::ExitArmed, InputEvent::ExitCombo]);
    }

    #[test]
    fn when_a_pad_leaves_the_glyphs_follow_the_one_left() {
        let fake = Fake {
            events: vec![
                PadEvent::Connected {
                    id: 1,
                    kind: PadKind::PlayStation,
                    name: "DualSense".into(),
                },
                PadEvent::Disconnected { id: 1 },
            ],
            pads: vec![Pad {
                kind: PadKind::Nintendo,
                name: "Pro".into(),
                ..pad(2, &[])
            }],
        };
        let mut pump = Pump::new(Box::new(fake));
        let got = step(&mut pump, &handle());
        assert_eq!(
            got[1..],
            [
                InputEvent::PadChanged {
                    kind: PadKind::PlayStation,
                    name: "DualSense".into(),
                    connected: false
                },
                InputEvent::PadChanged {
                    kind: PadKind::Nintendo,
                    name: "Pro".into(),
                    connected: true
                },
            ]
        );
    }

    #[test]
    fn a_hat_d_pad_navigates_like_the_stick() {
        assert_eq!(stick_navs(&[(0.0, 0.0), (1.0, 1.0)]), [Nav::Right, Nav::Up]);
        assert_eq!(stick_navs(&[(-0.9, 0.0), (-1.0, 0.0)]), [Nav::Left]);
        assert!(stick_navs(&[(0.3, -0.5), (0.0, 0.0)]).is_empty());
    }

    #[test]
    fn a_frame_maps_buttons_through_the_profile() {
        let mut p = Profile::default_for(PadKind::Xbox, true);
        let f = frame(&[Btn::South, Btn::Up], &[Nav::Up, Nav::Right], &p);
        assert_eq!(f.navs, vec![Nav::Accept, Nav::Up, Nav::Right]);
        assert!(!f.select && !f.menu);
        let f = frame(&[Btn::Start], &[], &p);
        assert!(f.menu && f.navs.is_empty(), "Menu waits for the release");
        p.assign(Btn::R3, Nav::Select);
        let f = frame(&[Btn::R3, Btn::Select], &[], &p);
        assert!(f.select, "R3 now does Surprise me");
        assert!(f.navs.is_empty(), "Select lost its action to R3");
    }
}
