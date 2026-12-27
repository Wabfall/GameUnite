//! GameUnite application layer: settings, import pipeline, game resolution.

pub mod android;
pub mod android_apps;
pub mod autostart;
pub mod capabilities;
pub mod cheevos;
pub mod cli;
pub mod credentials;
pub mod discover;
pub mod disks;
pub mod emulators;
pub mod esde_sync;
pub mod frontends;
pub mod gamenative;
pub mod home;
pub mod media_files;
pub mod migrate_systems;
pub mod misplaced;
pub mod modes;
pub mod organise;
pub mod pads;
pub mod pc_library;
pub mod pipeline;
pub mod play;
pub mod prepare;
pub mod ps3_firmware;
pub mod quality;
pub mod remote_host;
pub mod resolve;
pub mod retroarch_android;
pub mod rom_check;
pub mod roots;
pub mod save_state;
pub mod scrape_run;
pub mod settings;
pub mod settings_edit;
pub mod setup;
pub mod steam;
pub mod steam_shortcut;
pub mod store_auth;
pub mod stores;
pub mod themes;
pub mod watch;

pub use gu_remote::{
    apollo, client as remote_client, firewall, host_prep, moonlight, moonlight_settings, network,
    play as remote_play, streamer_web,
};
