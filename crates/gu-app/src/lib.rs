//! GameUnite application layer: settings, import pipeline, game resolution.

pub mod android;
pub mod cheevos;
pub mod credentials;
pub mod discover;
pub mod emulators;
pub mod esde_sync;
pub mod frontends;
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
pub mod rom_check;
pub mod roots;
pub mod save_state;
pub mod scrape_run;
pub mod settings;
pub mod settings_edit;
pub mod steam;
pub mod store_auth;
pub mod stores;
pub mod themes;
pub mod watch;

pub use gu_device::{
    android_apps, autostart, capabilities, disks, gamenative, retroarch_android, steam_shortcut,
};
pub use gu_remote::{
    apollo, client as remote_client, firewall, host_prep, moonlight, moonlight_settings, network,
    play as remote_play, streamer_web,
};
