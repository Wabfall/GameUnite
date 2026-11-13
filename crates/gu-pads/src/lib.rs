//! Pads for the emulators (spec emulation §6): who is plugged in as SDL sees it, which
//! player each pad is, and what to write in each emulator.

pub mod adapters;
pub mod guids;
pub mod model;
pub mod players;
pub mod sdl;

pub use model::{Btn, Hotkeys, Pad, PadType, Player};
