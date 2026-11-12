//! Graphics quality for the emulators (spec emulation §7): what the PC and the screen can do,
//! the internal resolution that follows, and the settings each emulator gets.

pub mod games;
pub mod hardware;
pub mod presets;
pub mod scale;
pub mod target;
pub mod tier;

pub use hardware::{Display, Gpu, GpuVendor, HardwareProbe};
pub use tier::Tier;
