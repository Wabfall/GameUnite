//! Gamepads read by the core: navigation commands with repeat, pad kind for glyphs.

pub mod combo;
pub mod map;
pub mod repeat;
pub mod thread;

pub use combo::ExitCombo;
pub use map::{nav_for, pad_kind, Btn, Nav, PadKind};
pub use repeat::Repeater;
pub use thread::{spawn, InputEvent};
