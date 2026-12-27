//! Remote play: a PC shares its games, another device plays them.
//!
//! `gu-link` is the protocol between two GameUnite; this crate is what each side does with it and
//! with the applications that carry the picture (Sunshine or Apollo on the PC, Moonlight or
//! Artemis on the device). It knows nothing of the settings, the launcher or the window: they
//! give it what it needs.
//!
//! - The device: `client` (pairing, the PCs' libraries), `network` (where a PC answered),
//!   `play` (a session, from the wake-up to the end), `moonlight` and `moonlight_settings`.
//! - The PC: `host_prep` (one question prepares everything), `apollo`, `firewall`,
//!   `streamer_web`.

pub mod apollo;
pub mod client;
pub mod firewall;
pub mod host_prep;
pub mod moonlight;
pub mod moonlight_settings;
pub mod network;
pub mod play;
pub mod streamer_web;
