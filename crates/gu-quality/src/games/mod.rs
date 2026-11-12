//! Per-game enhancements: Dolphin codes, RPCS3 patches and the files they live in.

pub mod dolphin;
pub mod iso9660;
pub mod names;
pub mod rpcs3;

pub use names::{kind, Kind};
pub use rpcs3::{
    load_patch_yml, param_sfo, param_sfo_of_game, patch_intents, patches_for, Patch, Sfo,
};
