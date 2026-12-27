//! Emulator installation (spec emulation §5): catalogue, download, extraction, installs,
//! RetroArch cores and system files. Nothing here is hosted by GameUnite: everything is
//! downloaded from the emulator's author, when the user asks.

pub mod android;
pub mod bios;
pub mod catalog;
pub mod cores;
pub mod download;
pub mod extract;
pub mod installs;
pub mod linux;
pub mod live;
pub mod macos;
pub mod refresh;
pub mod remote;
pub mod tools;

pub use catalog::{Archive, Asset, Catalog, Entry, Policy, PortableStep};
