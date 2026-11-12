//! Shared types of GameUnite.

pub mod model;
pub mod paths;
pub mod platform;

pub use model::{GameId, GameMeta, MediaKind, SystemInfo};
pub use paths::AppPaths;
pub use platform::Platform;
