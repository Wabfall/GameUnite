//! Shared types of GameUnite.

pub mod arch;
pub mod model;
pub mod paths;
pub mod platform;
pub mod storage;
pub mod sync;
pub mod time;
pub mod title;

pub use model::{GameId, GameMeta, MediaKind, SystemInfo};
pub use paths::AppPaths;
pub use platform::Platform;
pub use storage::{Entry, FsStorage, Loc, SafBridge, SafEntry, SafeStorage, Storage};
pub use sync::locked;
