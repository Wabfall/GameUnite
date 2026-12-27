//! The controllers and the keys.

use super::*;
use crate::events::{InputMap, PadChanged};
use anyhow::anyhow;
use gu_app::settings::input_config;
#[cfg(desktop)]
use gu_input::InputHandle;
use gu_input::{Btn, Nav, PadKind, REMAP_ACTIONS, REMAP_BUTTONS};
use gu_pads::sdl::PadSource;
use std::path::PathBuf;

impl AppState {
    #[cfg(desktop)]
    pub fn set_input(&self, h: InputHandle) {
        *locked(&self.controls.input) = Some(h);
    }

    pub(super) fn apply_input(&self) {
        if let Some(h) = locked(&self.controls.input).as_ref() {
            h.set_config(input_config(&self.settings()));
        }
    }

    /// Slower gamepad polling while the interface sleeps (a game runs).
    pub fn set_input_idle(&self, on: bool) {
        if let Some(h) = locked(&self.controls.input).as_ref() {
            h.set_idle(on);
        }
    }

    /// Settings › Controls: buttons are reported instead of navigating.
    pub fn set_capture(&self, on: bool) {
        if let Some(h) = locked(&self.controls.input).as_ref() {
            h.set_capture(on);
        }
    }

    pub fn input_map(&self) -> InputMap {
        let s = self.settings();
        let cfg = input_config(&s);
        InputMap {
            profiles: PadKind::ALL
                .iter()
                .map(|k| (k.as_str().to_string(), cfg.profile(*k).actions()))
                .collect(),
            customized: s.input.profiles.keys().cloned().collect(),
        }
    }

    /// `btn` now does `action` on this kind of pad (swapped with the button that did it).
    pub fn remap_pad(&self, kind: &str, action: &str, btn: &str) -> anyhow::Result<InputMap> {
        let invalid = || anyhow!("setting_invalid:input.profiles");
        let k = PadKind::parse(kind).ok_or_else(invalid)?;
        let n = Nav::parse(action)
            .filter(|n| REMAP_ACTIONS.contains(n))
            .ok_or_else(invalid)?;
        let b = Btn::parse(btn)
            .filter(|b| REMAP_BUTTONS.contains(b))
            .ok_or_else(invalid)?;
        let s = self.settings();
        let mut p = input_config(&s).profile(k).clone();
        p.assign(b, n);
        let mut profiles = s.input.profiles;
        profiles.insert(kind.to_string(), p.to_stored());
        self.settings_set("input.profiles", serde_json::to_value(profiles)?)?;
        Ok(self.input_map())
    }

    /// Back to the default profile of this kind of pad.
    pub fn reset_pad(&self, kind: &str) -> anyhow::Result<InputMap> {
        let mut profiles = self.settings().input.profiles;
        profiles.remove(kind);
        self.settings_set("input.profiles", serde_json::to_value(profiles)?)?;
        Ok(self.input_map())
    }

    /// The last gamepad seen, so an interface opened after the pad still knows it.
    #[cfg(desktop)]
    pub fn set_pad(&self, pad: PadChanged) {
        *locked(&self.controls.pad) = Some(pad);
    }

    pub fn pad_state(&self) -> Option<PadChanged> {
        locked(&self.controls.pad).clone()
    }

    pub(super) fn players_file(&self) -> PathBuf {
        self.paths.emulators_config_dir().join("players.json")
    }

    /// Pads seen by SDL, player 1 first as saved in `players.json`.
    pub fn players(&self) -> Vec<gu_pads::Player> {
        gu_pads::players::assign(
            &gu_pads::sdl::Sdl3::locate().pads(),
            &gu_pads::players::load(&self.players_file()),
        )
    }

    /// The pad of `key` becomes player 1 at the next launch.
    pub fn set_player_one(&self, key: &str) -> anyhow::Result<Vec<gu_pads::Player>> {
        let path = self.players_file();
        let saved = gu_pads::players::load(&path);
        gu_pads::players::save(&path, &gu_pads::players::make_first(&saved, key))?;
        Ok(self.players())
    }
}
