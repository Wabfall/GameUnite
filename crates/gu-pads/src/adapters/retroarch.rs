//! RetroArch: SDL2 driver, the mapping comes from RetroArch's own autoconfig profiles; GameUnite
//! sets the pad of each player and the hotkeys (SDL GameController button numbers).

use super::PadCtx;
use crate::model::Btn;
use gu_emu::{Domain, Intent, KeyPath, Value};

/// `(button number, axis)`: SDL GameController numbering used by RetroArch's sdl2 driver.
fn code(b: Btn) -> (Option<u8>, Option<&'static str>) {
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
fn hotkey(out: &mut Vec<Intent>, name: &str, b: Btn) {
    let (btn, axis) = code(b);
    out.push(cfg(
        &format!("input_{name}_btn"),
        btn.map_or("nul".to_string(), |n| n.to_string()),
        "raccourcis communs",
    ));
    out.push(cfg(
        &format!("input_{name}_axis"),
        axis.unwrap_or("nul"),
        "raccourcis communs",
    ));
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let mut out = vec![cfg("input_joypad_driver", "sdl2", "manettes par SDL")];
    for p in ctx.players {
        out.push(cfg(
            &format!("input_player{}_joypad_index", p.n),
            p.pad.index.to_string(),
            &format!("joueur {} : {}", p.n, p.pad.name),
        ));
    }
    let h = ctx.hotkeys;
    let (m, _) = code(h.modifier);
    out.push(cfg(
        "input_enable_hotkey_btn",
        m.map_or("nul".into(), |n| n.to_string()),
        "raccourcis communs",
    ));
    hotkey(&mut out, "menu_toggle", h.menu);
    hotkey(&mut out, "save_state", h.save);
    hotkey(&mut out, "load_state", h.load);
    hotkey(&mut out, "state_slot_decrease", h.slot_prev);
    hotkey(&mut out, "state_slot_increase", h.slot_next);
    hotkey(&mut out, "hold_fast_forward", h.fast_forward);
    hotkey(&mut out, "rewind", h.rewind);
    hotkey(&mut out, "pause_toggle", h.pause);
    hotkey(&mut out, "screenshot", h.screenshot);
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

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
}
