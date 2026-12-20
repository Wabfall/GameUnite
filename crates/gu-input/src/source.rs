//! Where pads come from. The gamepad thread reads one `Source`; on macOS it merges two, each
//! pad read by exactly one of them:
//!
//! - Apple's GameController framework, for the pads macOS decodes itself (Xbox, PlayStation,
//!   Switch, MFi). Its Xbox driver hides the buttons from plain HID: the pad shows up in gilrs
//!   with no button and no axis, connected but deaf.
//! - gilrs, for every other pad (DirectInput and generic USB pads, adapters), minus the ones
//!   macOS says it handles (`GCController.supportsHIDDevice`), so none is read twice.
//!
//! Windows and Linux read gilrs alone.

use crate::{pad_kind, Btn, PadKind};
use gilrs::{Axis, Button, EventType, Gilrs, GilrsBuilder};
use std::collections::HashSet;

/// One pad this frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pad {
    pub id: usize,
    pub kind: PadKind,
    pub name: String,
    pub held: Vec<Btn>,
    /// Left stick, Y positive upwards.
    pub stick: (f32, f32),
    /// D-pad reported as a hat (axes, no D-pad buttons), Y positive upwards.
    pub hat: (f32, f32),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PadEvent {
    Connected {
        id: usize,
        kind: PadKind,
        name: String,
    },
    Disconnected {
        id: usize,
    },
    /// A button changed; `held` is the pad's buttons at that moment (the exit combo follows
    /// each press: sampled once a frame, a short press was missed).
    Buttons {
        id: usize,
        held: Vec<Btn>,
    },
}

pub(crate) trait Source {
    /// Events since the last call, oldest first.
    fn poll(&mut self, out: &mut Vec<PadEvent>);
    /// The pads connected now.
    fn pads(&self) -> Vec<Pad>;
}

pub(crate) const BUTTONS: [(Button, Btn); 16] = [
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

/// Decides, from a pad's USB ids, that another source reads it.
pub(crate) type Skip = Box<dyn FnMut(Option<u16>, Option<u16>) -> bool>;

pub(crate) struct GilrsSource {
    gilrs: Gilrs,
    skip: Option<Skip>,
    /// Pads another source reads: their events are dropped.
    skipped: HashSet<usize>,
    /// Connections found at start, reported by the first `poll`.
    pending: Vec<PadEvent>,
}

impl GilrsSource {
    /// `None` when gilrs cannot start (no gamepad support on this system).
    pub fn new(extra_mappings: Option<&str>, skip: Option<Skip>) -> Option<Self> {
        let mut builder = GilrsBuilder::new();
        if let Some(m) = extra_mappings {
            builder = builder.add_mappings(m);
        }
        let gilrs = builder.build().ok()?;
        let mut s = GilrsSource {
            gilrs,
            skip,
            skipped: HashSet::new(),
            pending: Vec::new(),
        };
        let ids: Vec<_> = s.gilrs.gamepads().map(|(id, _)| id).collect();
        for gid in ids {
            if let Some(ev) = s.connect(gid) {
                s.pending.push(ev);
            }
        }
        Some(s)
    }

    fn connect(&mut self, gid: gilrs::GamepadId) -> Option<PadEvent> {
        let id = usize::from(gid);
        let gp = self.gilrs.gamepad(gid);
        let (vendor, product, name) = (gp.vendor_id(), gp.product_id(), gp.name().to_string());
        if self.skip.as_mut().is_some_and(|skip| skip(vendor, product)) {
            self.skipped.insert(id);
            return None;
        }
        self.skipped.remove(&id);
        Some(PadEvent::Connected {
            id,
            kind: pad_kind(vendor, product, &name),
            name,
        })
    }

    fn held(&self, gid: gilrs::GamepadId) -> Vec<Btn> {
        let gp = self.gilrs.gamepad(gid);
        BUTTONS
            .iter()
            .filter(|(b, _)| gp.is_pressed(*b))
            .map(|(_, b)| *b)
            .collect()
    }
}

impl Source for GilrsSource {
    fn poll(&mut self, out: &mut Vec<PadEvent>) {
        out.append(&mut self.pending);
        while let Some(ev) = self.gilrs.next_event() {
            let id = usize::from(ev.id);
            match ev.event {
                EventType::Connected => {
                    if let Some(e) = self.connect(ev.id) {
                        out.push(e);
                    }
                }
                EventType::Disconnected => {
                    if !self.skipped.remove(&id) {
                        out.push(PadEvent::Disconnected { id });
                    }
                }
                EventType::ButtonPressed(..) | EventType::ButtonReleased(..)
                    if !self.skipped.contains(&id) =>
                {
                    out.push(PadEvent::Buttons {
                        id,
                        held: self.held(ev.id),
                    });
                }
                _ => {}
            }
        }
    }

    fn pads(&self) -> Vec<Pad> {
        self.gilrs
            .gamepads()
            .filter(|(gid, _)| !self.skipped.contains(&usize::from(*gid)))
            .map(|(gid, gp)| Pad {
                id: usize::from(gid),
                kind: pad_kind(gp.vendor_id(), gp.product_id(), gp.name()),
                name: gp.name().to_string(),
                held: self.held(gid),
                stick: (gp.value(Axis::LeftStickX), gp.value(Axis::LeftStickY)),
                hat: (gp.value(Axis::DPadX), gp.value(Axis::DPadY)),
            })
            .collect()
    }
}

/// Several sources read as one. Their pad ids must not collide.
#[cfg(any(target_os = "macos", test))]
pub(crate) struct Merged(pub Vec<Box<dyn Source>>);

#[cfg(any(target_os = "macos", test))]
impl Source for Merged {
    fn poll(&mut self, out: &mut Vec<PadEvent>) {
        for s in &mut self.0 {
            s.poll(out);
        }
    }

    fn pads(&self) -> Vec<Pad> {
        self.0.iter().flat_map(|s| s.pads()).collect()
    }
}

/// The sources of this platform, `None` when there is none.
pub(crate) fn open(extra_mappings: Option<&str>) -> Option<Box<dyn Source>> {
    #[cfg(target_os = "macos")]
    {
        let apple = crate::apple::AppleSource::new();
        let skip: Skip = Box::new(crate::apple::handles);
        let gilrs = GilrsSource::new(extra_mappings, Some(skip));
        let mut all: Vec<Box<dyn Source>> = vec![Box::new(apple)];
        if let Some(g) = gilrs {
            all.push(Box::new(g));
        }
        Some(Box::new(Merged(all)))
    }
    #[cfg(not(target_os = "macos"))]
    {
        GilrsSource::new(extra_mappings, None).map(|g| Box::new(g) as Box<dyn Source>)
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    /// A source tests drive by hand.
    #[derive(Default)]
    pub struct Fake {
        pub events: Vec<PadEvent>,
        pub pads: Vec<Pad>,
    }

    impl Source for Fake {
        fn poll(&mut self, out: &mut Vec<PadEvent>) {
            out.append(&mut self.events);
        }
        fn pads(&self) -> Vec<Pad> {
            self.pads.clone()
        }
    }

    pub fn pad(id: usize, held: &[Btn]) -> Pad {
        Pad {
            id,
            kind: PadKind::Xbox,
            name: format!("pad {id}"),
            held: held.to_vec(),
            stick: (0.0, 0.0),
            hat: (0.0, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::*;
    use super::*;

    #[test]
    fn merged_sources_keep_every_pad_and_event_in_order() {
        let a = Fake {
            events: vec![PadEvent::Disconnected { id: 1 }],
            pads: vec![pad(1, &[Btn::South])],
        };
        let b = Fake {
            events: vec![PadEvent::Buttons {
                id: 1 << 20,
                held: vec![],
            }],
            pads: vec![pad(1 << 20, &[])],
        };
        let mut m = Merged(vec![Box::new(a), Box::new(b)]);
        let mut out = Vec::new();
        m.poll(&mut out);
        assert_eq!(
            out,
            [
                PadEvent::Disconnected { id: 1 },
                PadEvent::Buttons {
                    id: 1 << 20,
                    held: vec![]
                }
            ]
        );
        let ids: Vec<_> = m.pads().iter().map(|p| p.id).collect();
        assert_eq!(ids, [1, 1 << 20]);
    }
}
