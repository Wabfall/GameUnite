//! macOS: the pads Apple's GameController framework decodes (Xbox, PlayStation, Switch, MFi).
//!
//! Its Xbox driver presents the pad to plain HID as one opaque vendor report: gilrs sees it
//! connected, with no button and no axis. The framework reads it. `handles` tells the gilrs
//! source which pads to leave to this one, so each pad has exactly one reader.

use crate::source::{Pad, PadEvent, Source};
use crate::{pad_kind, Btn, PadKind};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, Bool};
use objc2::{msg_send, ClassType};
use objc2_core_foundation::{CFDictionary, CFNumber, CFString};
use objc2_foundation::NSString;
use objc2_game_controller::{GCController, GCControllerElement, GCDevice, GCExtendedGamepad};
use objc2_io_kit::{IOHIDDevice, IOHIDManager};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};

/// Apple pads get ids from here up: gilrs's ids are small and never reach it.
const FIRST_ID: usize = 1 << 20;

struct Known {
    id: usize,
    controller: Retained<GCController>,
    gamepad: Retained<GCExtendedGamepad>,
    kind: PadKind,
    name: String,
    /// The framework names a Nintendo pad's buttons by their label (A is the east button):
    /// read them by position, like every other pad.
    by_label: bool,
}

pub(crate) struct AppleSource {
    known: Vec<Known>,
    next_id: usize,
    /// Button events from the framework's handlers (they run on the main queue).
    queue: Arc<Mutex<Vec<PadEvent>>>,
}

impl AppleSource {
    pub fn new() -> Self {
        // The exit combo works while a game has the focus.
        unsafe { GCController::setShouldMonitorBackgroundEvents(true) };
        AppleSource {
            known: Vec::new(),
            next_id: FIRST_ID,
            queue: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn add(&mut self, controller: Retained<GCController>, out: &mut Vec<PadEvent>) {
        // Pads without the extended profile (Siri Remote, micro gamepads) cannot navigate.
        let Some(gamepad) = (unsafe { controller.extendedGamepad() }) else {
            return;
        };
        let category = unsafe { controller.productCategory() }.to_string();
        let vendor = unsafe { controller.vendorName() }.map(|s| s.to_string());
        let kind = kind_of(&category, vendor.as_deref());
        let name = vendor.filter(|v| !v.is_empty()).unwrap_or(category);
        let by_label = kind == PadKind::Nintendo
            && symbol(&unsafe { gamepad.buttonA() }.into_super())
                .is_some_and(|s| s.starts_with("a."));
        let id = self.next_id;
        self.next_id += 1;
        let queue = Arc::clone(&self.queue);
        let handler = RcBlock::new(
            move |gp: std::ptr::NonNull<GCExtendedGamepad>,
                  _el: std::ptr::NonNull<GCControllerElement>| {
                let gp = unsafe { gp.as_ref() };
                let held = held(gp, by_label);
                if let Ok(mut q) = queue.lock() {
                    // Axes change at every frame: only button changes matter here.
                    let changed = !q.iter().rev().any(|e| {
                        matches!(e, PadEvent::Buttons { id: i, held: h } if *i == id && *h == held)
                    });
                    if changed {
                        q.push(PadEvent::Buttons { id, held });
                    }
                }
            },
        );
        unsafe { gamepad.setValueChangedHandler(RcBlock::as_ptr(&handler)) };
        out.push(PadEvent::Connected {
            id,
            kind,
            name: name.clone(),
        });
        self.known.push(Known {
            id,
            controller,
            gamepad,
            kind,
            name,
            by_label,
        });
    }
}

impl Source for AppleSource {
    fn poll(&mut self, out: &mut Vec<PadEvent>) {
        let now = unsafe { GCController::controllers() };
        let now: Vec<Retained<GCController>> = now.iter().collect();
        let mut gone = Vec::new();
        self.known.retain(|k| {
            let here = now
                .iter()
                .any(|c| Retained::as_ptr(c) == Retained::as_ptr(&k.controller));
            if !here {
                unsafe { k.gamepad.setValueChangedHandler(std::ptr::null_mut()) };
                gone.push(k.id);
            }
            here
        });
        let mut events = Vec::new();
        for c in now {
            if !self
                .known
                .iter()
                .any(|k| Retained::as_ptr(&k.controller) == Retained::as_ptr(&c))
            {
                self.add(c, &mut events);
            }
        }
        // Button changes keep their order; a pad that left reports nothing more.
        let mut queued = std::mem::take(&mut *self.queue.lock().unwrap_or_else(|e| e.into_inner()));
        queued.retain(|e| !matches!(e, PadEvent::Buttons { id, .. } if gone.contains(id)));
        out.extend(gone.into_iter().map(|id| PadEvent::Disconnected { id }));
        out.extend(events);
        out.extend(queued);
    }

    fn pads(&self) -> Vec<Pad> {
        self.known
            .iter()
            .map(|k| {
                let stick = unsafe { k.gamepad.leftThumbstick() };
                Pad {
                    id: k.id,
                    kind: k.kind,
                    name: k.name.clone(),
                    held: held(&k.gamepad, k.by_label),
                    stick: unsafe { (stick.xAxis().value(), stick.yAxis().value()) },
                    // The framework reports every D-pad as buttons.
                    hat: (0.0, 0.0),
                }
            })
            .collect()
    }
}

/// The pad kind from the framework's product category ("Xbox One", "DualSense", "Switch Pro
/// Controller", "MFi"...) and vendor name.
fn kind_of(category: &str, vendor: Option<&str>) -> PadKind {
    match pad_kind(None, None, category) {
        PadKind::Generic => pad_kind(None, None, vendor.unwrap_or_default()),
        k => k,
    }
}

fn symbol(el: &GCControllerElement) -> Option<String> {
    unsafe { el.sfSymbolsName() }.map(|s: Retained<NSString>| s.to_string())
}

/// The buttons held, by position (South is the bottom face button).
fn held(gp: &GCExtendedGamepad, by_label: bool) -> Vec<Btn> {
    unsafe {
        let (south, east, west, north) = if by_label {
            (gp.buttonB(), gp.buttonA(), gp.buttonY(), gp.buttonX())
        } else {
            (gp.buttonA(), gp.buttonB(), gp.buttonX(), gp.buttonY())
        };
        let dpad = gp.dpad();
        let mut out = Vec::new();
        let mut push = |on: bool, b: Btn| {
            if on {
                out.push(b);
            }
        };
        push(south.isPressed(), Btn::South);
        push(east.isPressed(), Btn::East);
        push(west.isPressed(), Btn::West);
        push(north.isPressed(), Btn::North);
        push(gp.leftShoulder().isPressed(), Btn::Lb);
        push(gp.rightShoulder().isPressed(), Btn::Rb);
        push(gp.leftTrigger().isPressed(), Btn::Lt);
        push(gp.rightTrigger().isPressed(), Btn::Rt);
        push(gp.buttonMenu().isPressed(), Btn::Start);
        push(
            gp.buttonOptions().is_some_and(|b| b.isPressed()),
            Btn::Select,
        );
        push(dpad.up().isPressed(), Btn::Up);
        push(dpad.down().isPressed(), Btn::Down);
        push(dpad.left().isPressed(), Btn::Left);
        push(dpad.right().isPressed(), Btn::Right);
        push(
            gp.leftThumbstickButton().is_some_and(|b| b.isPressed()),
            Btn::L3,
        );
        push(
            gp.rightThumbstickButton().is_some_and(|b| b.isPressed()),
            Btn::R3,
        );
        out
    }
}

thread_local! {
    /// Answers per (vendor, product): the HID registry walk is not free.
    static HANDLED: std::cell::RefCell<HashMap<(u16, u16), bool>> = Default::default();
}

/// True when the framework reads the HID pad with these USB ids (asked of macOS through
/// `+[GCController supportsHIDDevice:]`): the gilrs source leaves it alone.
pub(crate) fn handles(vendor: Option<u16>, product: Option<u16>) -> bool {
    let (Some(v), Some(p)) = (vendor, product) else {
        return false;
    };
    if let Some(known) = HANDLED.with(|h| h.borrow().get(&(v, p)).copied()) {
        return known;
    }
    let answer = ask(v, p);
    HANDLED.with(|h| h.borrow_mut().insert((v, p), answer));
    answer
}

fn ask(vendor: u16, product: u16) -> bool {
    let keys = [
        CFString::from_static_str("VendorID"),
        CFString::from_static_str("ProductID"),
    ];
    let values = [
        CFNumber::new_i32(vendor.into()),
        CFNumber::new_i32(product.into()),
    ];
    let dict = CFDictionary::<CFString, CFNumber>::from_slices(
        &[&*keys[0], &*keys[1]],
        &[&*values[0], &*values[1]],
    );
    let manager = IOHIDManager::new(None, 0);
    unsafe { manager.set_device_matching(Some(dict.as_opaque())) };
    manager.open(0);
    let found = manager.devices().is_some_and(|set| {
        let n = set.count().max(0) as usize;
        let mut raw: Vec<*const c_void> = vec![std::ptr::null(); n];
        unsafe { set.values(raw.as_mut_ptr()) };
        raw.into_iter().filter(|p| !p.is_null()).any(|p| {
            // SAFETY: the set holds IOHIDDeviceRefs, alive while `set` is.
            let dev: &IOHIDDevice = unsafe { &*(p as *const IOHIDDevice) };
            supports(dev)
        })
    });
    manager.close(0);
    found
}

fn supports(dev: &IOHIDDevice) -> bool {
    let cls: &AnyClass = GCController::class();
    let ok: Bool = unsafe { msg_send![cls, supportsHIDDevice: dev] };
    ok.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_product_category_gives_the_glyphs() {
        assert_eq!(kind_of("Xbox One", Some("Controller")), PadKind::Xbox);
        assert_eq!(kind_of("DualSense", None), PadKind::PlayStation);
        assert_eq!(kind_of("DualShock 4", None), PadKind::PlayStation);
        assert_eq!(kind_of("Switch Pro Controller", None), PadKind::Nintendo);
        assert_eq!(
            kind_of("Nintendo Switch Joy-Con (L/R)", None),
            PadKind::Nintendo
        );
        assert_eq!(kind_of("MFi", Some("8BitDo SN30 Pro")), PadKind::Nintendo);
        assert_eq!(kind_of("MFi", Some("Gamepad")), PadKind::Generic);
    }

    #[test]
    fn pads_without_usb_ids_stay_with_gilrs() {
        assert!(!handles(None, Some(1)));
        assert!(!handles(Some(1), None));
    }
}
