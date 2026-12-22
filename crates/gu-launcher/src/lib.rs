//! Launching games like ES-DE: command choice, emulator search, variables, processes.

pub mod command;
pub mod env;
pub mod find;
pub mod intent;
pub mod logs;
mod platform;
pub mod process;
pub mod spawn;
pub mod watch;
pub mod window;

pub use command::{choose_command, resolve, LaunchContext, Resolved};
pub use env::{AppAccess, HostEnv, RealEnv};
pub use find::{find_core, find_emulator, Found};
pub use intent::{parse_intent, Extra, Flag, IntentCtx, IntentError, IntentSpec};
#[cfg(all(unix, not(target_os = "macos")))]
pub use platform::in_gamescope;
pub use process::{close_windows, is_running, pids_under, processes, terminate, Tracked};
pub use spawn::{open_uri, spawn};
pub use watch::{Status, Watch};
pub use window::WindowMode;

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("system {0} has no launch command")]
    NoCommand(String),
    #[error("no find rule for emulator {0}")]
    NoRuleForEmulator(String),
    #[error("no find rule for core {0}")]
    NoRuleForCore(String),
    #[error("emulator {name} not found; tried: {}", tried.join(" | "))]
    EmulatorNotFound { name: String, tried: Vec<String> },
    #[error("core {file} ({name}) not found; tried: {}", tried.join(" | "))]
    CoreNotFound {
        name: String,
        file: String,
        tried: Vec<String>,
    },
    #[error("{0} used without an emulator")]
    NeedsEmulator(&'static str),
    #[error("unknown variable {0} in launch command")]
    UnknownVariable(String),
    #[error("%ESPATH% is needed but the ES-DE install folder is unknown")]
    MissingEsPath,
    #[error("empty launch command")]
    EmptyCommand,
    #[error("core {file} is built for {core}, but {emulator} runs as {runs}")]
    CoreArchitecture {
        file: String,
        /// Architectures of the core, `Apple Silicon` or `Intel + Apple Silicon`.
        core: String,
        emulator: String,
        /// What the emulator runs as here: the architecture its cores must have.
        runs: gu_core::arch::Arch,
    },
}
