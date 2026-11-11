//! Launching games like ES-DE: command choice, emulator search, variables, processes.

pub mod command;
pub mod env;
pub mod find;
pub mod spawn;

pub use command::{choose_command, resolve, LaunchContext, Resolved};
pub use env::{HostEnv, RealEnv};
pub use find::{find_core, find_emulator, Found};
pub use spawn::{open_uri, spawn};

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
    #[error("variable {0} is not supported yet (milestone 2)")]
    Unsupported(String),
    #[error("%ESPATH% is needed but the ES-DE install folder is unknown")]
    MissingEsPath,
    #[error("empty launch command")]
    EmptyCommand,
}
