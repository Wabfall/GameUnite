//! RetroArch: the mapping comes from RetroArch's own autoconfig profiles; GameUnite sets the
//! joypad driver, the pad of each player and the hotkeys in that driver's button numbers.
//!
//! Windows and Linux use the sdl2 driver. The Mac builds have no sdl2, only two drivers that
//! each read half the pads: `mfi` (Apple's GameController framework) the pads macOS decodes
//! (Xbox, PlayStation, Switch, MFi), `hid` every other one (Apple's Xbox driver hides its
//! pads' buttons from `hid`). Player 1's pad chooses; `hid` numbers buttons per pad, so its
//! hotkeys come from the pad's `hid` autoconfig profile.

use super::PadCtx;
use crate::model::{Btn, Pad, Player};
use gu_emu::{Domain, Intent, KeyPath, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Driver {
    Sdl2,
    Mfi,
    Hid,
}

impl Driver {
    fn name(self) -> &'static str {
        match self {
            Driver::Sdl2 => "sdl2",
            Driver::Mfi => "mfi",
            Driver::Hid => "hid",
        }
    }
}

/// The Mac driver for these players: `hid` when player 1's pad is one macOS does not decode,
/// `mfi` otherwise (no pad: `mfi`, RetroArch's default there).
fn mac_driver(players: &[Player]) -> Driver {
    match players.first() {
        Some(p) if !p.pad.apple => Driver::Hid,
        _ => Driver::Mfi,
    }
}

/// A button's `(btn, axis)` values in a driver's numbering.
type Code = (Option<String>, Option<String>);

fn code(driver: Driver, hid: Option<&HidProfile>, b: Btn) -> Code {
    let num = |(n, a): (Option<u8>, Option<&str>)| (n.map(|n| n.to_string()), a.map(String::from));
    match driver {
        Driver::Sdl2 => num(sdl_code(b)),
        Driver::Mfi => num(mfi_code(b)),
        Driver::Hid => hid.map(|p| p.code(b)).unwrap_or_default(),
    }
}

/// `mfi` sets libretro's `RETRO_DEVICE_ID_JOYPAD_*` bits (RetroArch's `mfi_joypad.m`): the
/// south face button is JOYPAD_B (0), east JOYPAD_A (8), west JOYPAD_Y (1), north JOYPAD_X (9).
/// Triggers are buttons 12 and 13 as well as axes 4 and 5: the buttons are used.
fn mfi_code(b: Btn) -> (Option<u8>, Option<&'static str>) {
    let n = match b {
        Btn::South => 0,
        Btn::West => 1,
        Btn::Back => 2,
        Btn::Start => 3,
        Btn::Up => 4,
        Btn::Down => 5,
        Btn::Left => 6,
        Btn::Right => 7,
        Btn::East => 8,
        Btn::North => 9,
        Btn::Lb => 10,
        Btn::Rb => 11,
        Btn::Lt => 12,
        Btn::Rt => 13,
        Btn::L3 => 14,
        Btn::R3 => 15,
    };
    (Some(n), None)
}

/// `(button number, axis)`: SDL GameController numbering used by RetroArch's sdl2 driver.
fn sdl_code(b: Btn) -> (Option<u8>, Option<&'static str>) {
    match b {
        Btn::South => (Some(0), None),
        Btn::East => (Some(1), None),
        Btn::West => (Some(2), None),
        Btn::North => (Some(3), None),
        Btn::Back => (Some(4), None),
        Btn::Start => (Some(6), None),
        Btn::L3 => (Some(7), None),
        Btn::R3 => (Some(8), None),
        Btn::Lb => (Some(9), None),
        Btn::Rb => (Some(10), None),
        Btn::Up => (Some(11), None),
        Btn::Down => (Some(12), None),
        Btn::Left => (Some(13), None),
        Btn::Right => (Some(14), None),
        Btn::Lt => (None, Some("+4")),
        Btn::Rt => (None, Some("+5")),
    }
}

/// RetroPad name of a button by position (RetroArch's B is the south face button).
fn retropad(b: Btn) -> &'static str {
    match b {
        Btn::South => "b",
        Btn::East => "a",
        Btn::West => "y",
        Btn::North => "x",
        Btn::Back => "select",
        Btn::Start => "start",
        Btn::Up => "up",
        Btn::Down => "down",
        Btn::Left => "left",
        Btn::Right => "right",
        Btn::Lb => "l",
        Btn::Rb => "r",
        Btn::Lt => "l2",
        Btn::Rt => "r2",
        Btn::L3 => "l3",
        Btn::R3 => "r3",
    }
}

/// A `hid` autoconfig profile of RetroArch: the pad's own button numbers
/// (`input_b_btn = "1"`, `input_up_btn = "h0up"`, `input_l2_axis = "+2"`...).
#[derive(Debug, Default)]
struct HidProfile(HashMap<String, String>);

impl HidProfile {
    fn parse(text: &str) -> Self {
        HidProfile(
            text.lines()
                .filter_map(|l| {
                    let (k, v) = l.split_once('=')?;
                    let k = k.trim();
                    (!k.starts_with('#'))
                        .then(|| (k.to_string(), v.trim().trim_matches('"').to_string()))
                })
                .collect(),
        )
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty() && *v != "nul")
    }

    /// The profile describes this pad: same USB ids, or the same device name.
    fn fits(&self, pad: &Pad) -> bool {
        if self.get("input_driver") != Some("hid") {
            return false;
        }
        let id = |k| self.get(k).and_then(|v| v.parse::<u32>().ok());
        match (id("input_vendor_id"), id("input_product_id")) {
            (Some(v), Some(p)) => v == u32::from(pad.vendor) && p == u32::from(pad.product),
            _ => self
                .get("input_device")
                .is_some_and(|d| d.eq_ignore_ascii_case(&pad.name)),
        }
    }

    fn code(&self, b: Btn) -> Code {
        let name = retropad(b);
        let btn = self.get(&format!("input_{name}_btn")).map(String::from);
        let axis = self.get(&format!("input_{name}_axis")).map(String::from);
        (btn, axis)
    }
}

/// Folders where RetroArch looks for autoconfig profiles: `joypad_autoconfig_dir` of
/// `retroarch.cfg`, then `autoconfig` next to the config folder and inside it.
fn autoconfig_dirs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(text) = std::fs::read_to_string(root.join("retroarch.cfg")) {
        if let Some(dir) = HidProfile::parse(&text).get("joypad_autoconfig_dir") {
            let dir = match dir.strip_prefix("~/") {
                Some(rest) => std::env::var_os("HOME").map(|h| PathBuf::from(h).join(rest)),
                None => (!dir.starts_with(':')).then(|| PathBuf::from(dir)),
            };
            out.extend(dir);
        }
    }
    out.push(root.join("autoconfig"));
    if let Some(parent) = root.parent() {
        out.push(parent.join("autoconfig"));
    }
    out
}

/// The `hid` profile of `pad`, in `dirs` or their `hid` subfolder.
fn hid_profile(dirs: &[PathBuf], pad: &Pad) -> Option<HidProfile> {
    dirs.iter()
        .flat_map(|d| [d.join("hid"), d.clone()])
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "cfg"))
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .map(|t| HidProfile::parse(&t))
        .find(|p| p.fits(pad))
}

fn cfg(key: &str, v: impl Into<String>, reason: &str) -> Intent {
    Intent::new(
        "main",
        KeyPath::new(&[key]),
        Value::Str(v.into()),
        Domain::Pads,
        reason,
    )
}

/// A hotkey: `_btn` or `_axis`, the other one cleared.
fn hotkey(out: &mut Vec<Intent>, name: &str, (btn, axis): Code) {
    out.push(cfg(
        &format!("input_{name}_btn"),
        btn.unwrap_or_else(|| "nul".into()),
        "raccourcis communs",
    ));
    out.push(cfg(
        &format!("input_{name}_axis"),
        axis.unwrap_or_else(|| "nul".into()),
        "raccourcis communs",
    ));
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let driver = if cfg!(target_os = "macos") {
        mac_driver(ctx.players)
    } else {
        Driver::Sdl2
    };
    intents_for(ctx, driver)
}

fn intents_for(ctx: &PadCtx, driver: Driver) -> Vec<Intent> {
    let mut out = vec![cfg(
        "input_joypad_driver",
        driver.name(),
        "pilote des manettes",
    )];
    for p in ctx.players {
        out.push(cfg(
            &format!("input_player{}_joypad_index", p.n),
            p.pad.index.to_string(),
            &format!("joueur {} : {}", p.n, p.pad.name),
        ));
    }
    let hid = match (driver, ctx.players.first()) {
        (Driver::Hid, Some(p)) => match hid_profile(&autoconfig_dirs(&ctx.det.root), &p.pad) {
            Some(profile) => Some(profile),
            // RetroArch has no profile for this pad either: the player binds it in RetroArch's
            // menu; hotkeys in unknown numbers would press the wrong buttons.
            None => return out,
        },
        _ => None,
    };
    let code = |b| code(driver, hid.as_ref(), b);
    let h = ctx.hotkeys;
    out.push(cfg(
        "input_enable_hotkey_btn",
        code(h.modifier).0.unwrap_or_else(|| "nul".into()),
        "raccourcis communs",
    ));
    for (name, b) in [
        ("menu_toggle", h.menu),
        ("save_state", h.save),
        ("load_state", h.load),
        ("state_slot_decrease", h.slot_prev),
        ("state_slot_increase", h.slot_next),
        ("hold_fast_forward", h.fast_forward),
        ("rewind", h.rewind),
        ("pause_toggle", h.pause),
        ("screenshot", h.screenshot),
    ] {
        hotkey(&mut out, name, code(b));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    use super::{intents_for, mac_driver, Driver, HidProfile};
    use crate::model::Pad;

    /// A pad macOS does not decode (8BitDo in D-input mode).
    fn generic(index: u32) -> Pad {
        Pad {
            name: "8BitDo N30 Pro 2".into(),
            vendor: 11720,
            product: 10341,
            apple: false,
            ..xbox(index)
        }
    }

    const N30: &str = r#"# 8BitDo N30 Pro2, D-Input mode
input_driver = "hid"
input_device = "8BitDo N30 Pro 2"
input_vendor_id = "11720"
input_product_id = "10341"
input_b_btn = "1"
input_a_btn = "0"
input_y_btn = "4"
input_x_btn = "3"
input_select_btn = "10"
input_start_btn = "11"
input_l_btn = "6"
input_r_btn = "7"
input_l2_btn = "8"
input_r2_btn = "9"
input_up_btn = "h0up"
input_down_btn = "h0down"
input_left_btn = "h0left"
input_right_btn = "h0right"
"#;

    #[test]
    fn on_a_mac_player_one_s_pad_chooses_the_driver() {
        assert_eq!(mac_driver(&[]), Driver::Mfi);
        assert_eq!(mac_driver(&players(vec![xbox(0)])), Driver::Mfi);
        assert_eq!(mac_driver(&players(vec![generic(0)])), Driver::Hid);
        assert_eq!(mac_driver(&players(vec![generic(0), xbox(1)])), Driver::Hid);
        assert_eq!(mac_driver(&players(vec![xbox(0), generic(1)])), Driver::Mfi);
    }

    #[test]
    fn hid_hotkeys_use_the_pad_s_own_profile() {
        let (d, det) = install(
            "retroarch.exe",
            &[],
            &[("retroarch.cfg", "retroarch/retroarch.cfg")],
        );
        let dir = d.path().join("autoconfig").join("hid");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("8BitDo_N30_Pro2.cfg"), N30).unwrap();
        std::fs::write(dir.join("Other.cfg"), "input_driver = \"hid\"\ninput_vendor_id = \"1\"\ninput_product_id = \"2\"\ninput_b_btn = \"99\"\n").unwrap();
        let p = players(vec![generic(0)]);
        let i = intents_for(
            &PadCtx {
                players: &p,
                hotkeys: &Hotkeys::default(),
                system: "snes",
                det: &det,
            },
            Driver::Hid,
        );
        let text = applied(&det, &i, &d.path().join("retroarch.cfg"));
        for line in [
            "input_joypad_driver = \"hid\"",
            "input_player1_joypad_index = \"0\"",
            // Default hotkeys: Select + RB (save), LB (load), D-pad (slots), RT, LT, X, B.
            "input_enable_hotkey_btn = \"10\"",
            "input_save_state_btn = \"7\"",
            "input_load_state_btn = \"6\"",
            "input_state_slot_decrease_btn = \"h0left\"",
            "input_state_slot_increase_btn = \"h0right\"",
            "input_hold_fast_forward_btn = \"9\"",
            "input_rewind_btn = \"8\"",
            "input_pause_toggle_btn = \"4\"",
            "input_screenshot_btn = \"0\"",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
    }

    #[test]
    fn hid_without_a_profile_sets_no_hotkey() {
        let (d, det) = install(
            "retroarch.exe",
            &[],
            &[("retroarch.cfg", "retroarch/retroarch.cfg")],
        );
        let p = players(vec![generic(0)]);
        let i = intents_for(
            &PadCtx {
                players: &p,
                hotkeys: &Hotkeys::default(),
                system: "snes",
                det: &det,
            },
            Driver::Hid,
        );
        let keys: Vec<String> = i.iter().map(|x| format!("{:?}", x.key)).collect();
        assert_eq!(i.len(), 2, "driver and player 1 only: {keys:?}");
        let text = applied(&det, &i, &d.path().join("retroarch.cfg"));
        assert!(text.contains("input_joypad_driver = \"hid\""), "{text}");
    }

    #[test]
    fn a_profile_fits_by_ids_or_by_name() {
        let p = HidProfile::parse(N30);
        assert!(p.fits(&generic(0)));
        assert!(!p.fits(&Pad {
            vendor: 1,
            ..generic(0)
        }));
        let by_name =
            HidProfile::parse("input_driver = \"hid\"\ninput_device = \"8bitdo n30 pro 2\"\n");
        assert!(by_name.fits(&generic(0)));
        let mfi =
            HidProfile::parse("input_driver = \"mfi\"\ninput_device = \"8BitDo N30 Pro 2\"\n");
        assert!(!mfi.fits(&generic(0)), "only hid profiles");
        assert_eq!(p.code(crate::model::Btn::Up), (Some("h0up".into()), None));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn players_and_hotkeys() {
        let (d, det) = install(
            "retroarch.exe",
            &[],
            &[("retroarch.cfg", "retroarch/retroarch.cfg")],
        );
        let p = players(vec![xbox(0), pro(1)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "snes",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("retroarch.cfg"));
        for line in [
            "input_joypad_driver = \"sdl2\"",
            "input_player1_joypad_index = \"0\"",
            "input_player2_joypad_index = \"1\"",
            "input_enable_hotkey_btn = \"4\"",
            "input_save_state_btn = \"10\"",
            "input_load_state_btn = \"9\"",
            "input_hold_fast_forward_axis = \"+5\"",
            "input_rewind_axis = \"+4\"",
            "input_menu_toggle_btn = \"3\"",
            "input_pause_toggle_btn = \"2\"",
            "input_screenshot_btn = \"1\"",
            "input_state_slot_decrease_btn = \"13\"",
            "input_state_slot_increase_btn = \"14\"",
        ] {
            assert!(text.contains(line), "{line}");
        }
    }

    /// The numbers of a RetroArch set up by hand on a Mac (`mfi`, same hotkeys).
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_keeps_the_mfi_driver_and_its_numbers() {
        let (d, det) = install(
            "retroarch.exe",
            &[],
            &[("retroarch.cfg", "retroarch/retroarch.cfg")],
        );
        let p = players(vec![xbox(0), pro(1)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "snes",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("retroarch.cfg"));
        for line in [
            "input_joypad_driver = \"mfi\"",
            "input_player2_joypad_index = \"1\"",
            "input_enable_hotkey_btn = \"2\"",
            "input_save_state_btn = \"11\"",
            "input_load_state_btn = \"10\"",
            "input_hold_fast_forward_btn = \"13\"",
            "input_hold_fast_forward_axis = \"nul\"",
            "input_rewind_btn = \"12\"",
            "input_screenshot_btn = \"8\"",
            "input_state_slot_decrease_btn = \"6\"",
            "input_state_slot_increase_btn = \"7\"",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
    }
}
