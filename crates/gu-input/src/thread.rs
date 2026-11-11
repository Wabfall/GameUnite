//! The gamepad thread: polls gilrs at 60 Hz and reports commands.

use crate::{nav_for, pad_kind, Btn, ExitCombo, Nav, PadKind, Repeater, SoloButtons};
use gilrs::{Axis, Button, EventType, Gilrs};
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    Nav(Nav),
    PadChanged {
        kind: PadKind,
        name: String,
        connected: bool,
    },
    /// Select + Start twice: leave the running game. Sent whatever window has the focus.
    ExitCombo,
}

const BUTTONS: [(Button, Btn); 14] = [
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
];

const STICK: f32 = 0.6;

/// Starts the thread. Without gamepad support (gilrs fails to start), the thread ends at once.
pub fn spawn(
    nintendo_confirm_east: bool,
    on_event: impl Fn(InputEvent) + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("gamepads".into())
        .spawn(move || {
            let Ok(mut gilrs) = Gilrs::new() else {
                return;
            };
            for (_, gp) in gilrs.gamepads() {
                on_event(InputEvent::PadChanged {
                    kind: pad_kind(gp.vendor_id(), gp.name()),
                    name: gp.name().to_string(),
                    connected: true,
                });
            }
            let mut repeater = Repeater::new();
            let mut combos: HashMap<usize, ExitCombo> = HashMap::new();
            let mut solos: HashMap<usize, SoloButtons> = HashMap::new();
            loop {
                while let Some(ev) = gilrs.next_event() {
                    let connected = match ev.event {
                        EventType::Connected => true,
                        EventType::Disconnected => false,
                        _ => continue,
                    };
                    let gp = gilrs.gamepad(ev.id);
                    if !connected {
                        repeater.forget(usize::from(ev.id));
                        combos.remove(&usize::from(ev.id));
                        solos.remove(&usize::from(ev.id));
                    }
                    let (kind, name) = (pad_kind(gp.vendor_id(), gp.name()), gp.name().to_string());
                    on_event(InputEvent::PadChanged {
                        kind,
                        name,
                        connected,
                    });
                }
                let now = Instant::now();
                for (id, gp) in gilrs.gamepads() {
                    let kind = pad_kind(gp.vendor_id(), gp.name());
                    let combo = combos.entry(usize::from(id)).or_default();
                    if combo.update(
                        gp.is_pressed(Button::Select),
                        gp.is_pressed(Button::Start),
                        gp.is_pressed(Button::LeftTrigger) || gp.is_pressed(Button::RightTrigger),
                        now,
                    ) {
                        on_event(InputEvent::ExitCombo);
                    }
                    let mut pressed: Vec<Nav> = BUTTONS
                        .iter()
                        .filter(|(b, _)| !matches!(b, Button::Select | Button::Start))
                        .filter(|(b, _)| gp.is_pressed(*b))
                        .map(|(_, btn)| nav_for(*btn, kind, nintendo_confirm_east))
                        .collect();
                    let x = gp.value(Axis::LeftStickX);
                    let y = gp.value(Axis::LeftStickY);
                    for (on, nav) in [
                        (x < -STICK, Nav::Left),
                        (x > STICK, Nav::Right),
                        (y > STICK, Nav::Up),
                        (y < -STICK, Nav::Down),
                    ] {
                        if on && !pressed.contains(&nav) {
                            pressed.push(nav);
                        }
                    }
                    let solo = solos.entry(usize::from(id)).or_default();
                    if let Some(nav) = solo.update(
                        gp.is_pressed(Button::Select),
                        gp.is_pressed(Button::Start),
                        !pressed.is_empty(),
                    ) {
                        on_event(InputEvent::Nav(nav));
                    }
                    for nav in repeater.update(usize::from(id), &pressed, now) {
                        on_event(InputEvent::Nav(nav));
                    }
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        })
}
