//! The gamepad thread: polls gilrs at 60 Hz and reports commands. Its configuration (profiles,
//! exit buttons) changes while it runs; in capture mode it reports raw buttons instead.

use crate::{
    pad_kind, Btn, ExitCombo, InputConfig, Nav, PadKind, Profile, Repeater, SoloButtons,
    REMAP_BUTTONS,
};
use gilrs::{Axis, Button, EventType, GilrsBuilder};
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

const BUTTONS: [(Button, Btn); 16] = [
    (Button::South, Btn::South),
    (Button::East, Btn::East),
    (Button::West, Btn::West),
    (Button::North, Btn::North),
    (Button::LeftTrigger, Btn::Lb),
    (Button::RightTrigger, Btn::Rb),
    (Button::LeftTrigger2, Btn::Lt),
    (Button::RightTrigger2, Btn::Rt),
    (Button::Start, Btn::Start),
    (Button::Select, Btn::Select),
    (Button::DPadUp, Btn::Up),
    (Button::DPadDown, Btn::Down),
    (Button::DPadLeft, Btn::Left),
    (Button::DPadRight, Btn::Right),
    (Button::LeftThumb, Btn::L3),
    (Button::RightThumb, Btn::R3),
];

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
    let mut builder = GilrsBuilder::new();
    if let Some(m) = extra_mappings.as_deref() {
        builder = builder.add_mappings(m);
    }
    let Ok(mut gilrs) = builder.build() else {
        return;
    };
    for (_, gp) in gilrs.gamepads() {
        on_event(InputEvent::PadChanged {
            kind: pad_kind(gp.vendor_id(), gp.product_id(), gp.name()),
            name: gp.name().to_string(),
            connected: true,
        });
    }
    let mut repeater = Repeater::new();
    let mut combos: HashMap<usize, ExitCombo> = HashMap::new();
    let mut solos: HashMap<usize, SoloButtons> = HashMap::new();
    let mut before: HashMap<usize, Vec<Btn>> = HashMap::new();
    loop {
        while let Some(ev) = gilrs.next_event() {
            let connected = match ev.event {
                EventType::Connected => true,
                EventType::Disconnected => false,
                // The exit combo follows each button event: gilrs's state is then the one of
                // that event. Sampled once a frame, a short press (pressed and released between
                // two frames, ~80 ms) was missed.
                EventType::ButtonPressed(..) | EventType::ButtonReleased(..) => {
                    let exit = h.config.read().unwrap_or_else(|e| e.into_inner()).exit;
                    let gp = gilrs.gamepad(ev.id);
                    let held = |b: Btn| {
                        BUTTONS
                            .iter()
                            .any(|(gb, bb)| *bb == b && gp.is_pressed(*gb))
                    };
                    let shoulder = [Btn::Lb, Btn::Rb]
                        .into_iter()
                        .any(|b| !exit.contains(&b) && held(b));
                    let combo = combos.entry(usize::from(ev.id)).or_default();
                    let before = combo.armed_since();
                    if combo.update(held(exit[0]), held(exit[1]), shoulder, Instant::now()) {
                        on_event(InputEvent::ExitCombo);
                    } else if combo.armed_since().is_some() && combo.armed_since() != before {
                        on_event(InputEvent::ExitArmed);
                    }
                    continue;
                }
                _ => continue,
            };
            let id = usize::from(ev.id);
            if !connected {
                repeater.forget(id);
                combos.remove(&id);
                solos.remove(&id);
                before.remove(&id);
            }
            let gp = gilrs.gamepad(ev.id);
            on_event(InputEvent::PadChanged {
                kind: pad_kind(gp.vendor_id(), gp.product_id(), gp.name()),
                name: gp.name().to_string(),
                connected,
            });
            // Another pad is still there: the glyphs follow it instead of disappearing.
            if !connected {
                if let Some((_, other)) = gilrs.gamepads().find(|(gid, _)| *gid != ev.id) {
                    on_event(InputEvent::PadChanged {
                        kind: pad_kind(other.vendor_id(), other.product_id(), other.name()),
                        name: other.name().to_string(),
                        connected: true,
                    });
                }
            }
        }
        let cfg = h.config.read().unwrap_or_else(|e| e.into_inner()).clone();
        let capture = h.capture.load(Ordering::SeqCst);
        let now = Instant::now();
        for (gid, gp) in gilrs.gamepads() {
            let id = usize::from(gid);
            let kind = pad_kind(gp.vendor_id(), gp.product_id(), gp.name());
            let held: Vec<Btn> = BUTTONS
                .iter()
                .filter(|(b, _)| gp.is_pressed(*b))
                .map(|(_, b)| *b)
                .collect();
            let prev = before.insert(id, held.clone()).unwrap_or_default();
            if capture {
                for &btn in held
                    .iter()
                    .filter(|b| !prev.contains(b) && REMAP_BUTTONS.contains(b))
                {
                    on_event(InputEvent::Button { btn, kind });
                }
                let _ = repeater.update(id, &[], now);
                solos.remove(&id);
                continue;
            }
            // The left stick, and the D-pad of pads that report it as a hat (axes, no DPad
            // buttons: many DirectInput and cheap USB pads, some GameCube adapters).
            let (x, y) = (gp.value(Axis::LeftStickX), gp.value(Axis::LeftStickY));
            let (hx, hy) = (gp.value(Axis::DPadX), gp.value(Axis::DPadY));
            let stick = stick_navs(&[(x, y), (hx, hy)]);
            let f = frame(&held, &stick, cfg.profile(kind));
            let solo = solos.entry(id).or_default();
            if let Some(nav) = solo.update(f.select, f.menu, !f.navs.is_empty()) {
                on_event(InputEvent::Nav(nav));
            }
            for nav in repeater.update(id, &f.navs, now) {
                on_event(InputEvent::Nav(nav));
            }
        }
        let idle = h.idle.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(if idle { 50 } else { 16 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Profile;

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
