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
