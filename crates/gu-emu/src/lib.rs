//! Emulator configuration, changed safely (spec emulation §4): known emulators, where their
//! files are, editors that only touch the lines they change, and `apply` with a registry of the
//! keys GameUnite owns, so a user's own change is never overwritten and everything can be
//! given back.

pub mod apply;
pub mod cfg;
pub mod detect;
pub mod discover;
pub mod doc;
pub mod ini;
pub mod inilist;
pub mod json;
pub mod known;
pub mod model;
pub mod registry;
pub mod text;
pub mod toml;
pub mod version;
pub mod whole;
pub mod xml;
pub mod yaml;

pub use apply::{apply, release, ApplyOpts, Change, Report};
pub use detect::{detect, detect_on, Detected, DirEnv, HostOs, Layout, RealDirs, SandboxDirs};
pub use doc::{open, Doc, EditError};
pub use known::{
    by_id, first_start, identify, is_tool, AndroidConfig, EmulatorDef, FileDef, FirstStart, Marker,
    KNOWN,
};
pub use model::{Domain, Format, Intent, KeyPath, Sep, Value};
pub use registry::Registry;
