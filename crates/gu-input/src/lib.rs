//! Gamepads read by the core: navigation commands with repeat, pad kind for glyphs,
//! remappable profiles and a capture mode for the settings.

pub mod combo;
pub mod map;
pub mod profile;
pub mod repeat;
pub mod solo;
mod source;
pub mod thread;

#[cfg(target_os = "macos")]
mod apple;

pub use combo::ExitCombo;
pub use map::{nav_for, pad_kind, Btn, Nav, PadKind};
pub use profile::{check_exit_buttons, InputConfig, Profile, REMAP_ACTIONS, REMAP_BUTTONS};
pub use repeat::Repeater;
pub use solo::SoloButtons;
pub use thread::{spawn, InputEvent, InputHandle};

/// True when macOS decodes the pad with these USB ids itself (Apple's GameController framework:
/// Xbox, PlayStation, Switch, MFi). Its Xbox driver hides such a pad's buttons from plain HID,
/// so HID readers (gilrs, RetroArch's `hid` driver) must leave it to the framework. Always
/// false elsewhere than macOS.
pub fn apple_decodes(vendor: u16, product: u16) -> bool {
    #[cfg(target_os = "macos")]
    {
        apple::handles(Some(vendor), Some(product))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (vendor, product);
        false
    }
}
