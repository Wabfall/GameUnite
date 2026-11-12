//! PCSX2 (`[Pad1..4]`, `[Hotkeys]` of PCSX2.ini) and DuckStation (`settings.ini`): bindings
//! `SDL-<index>/<input>`, chords `A & B`, a hotkey repeated for pad and keyboard.

use super::PadCtx;
use crate::model::{Btn, Player};
use gu_emu::{Domain, Intent, KeyPath, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Pcsx2,
    DuckStation,
}

/// SDL input names shared by PCSX2 and DuckStation.
fn input(b: Btn) -> &'static str {
    match b {
        Btn::South => "FaceSouth",
        Btn::East => "FaceEast",
        Btn::West => "FaceWest",
        Btn::North => "FaceNorth",
        Btn::Back => "Back",
        Btn::Start => "Start",
        Btn::Lb => "LeftShoulder",
        Btn::Rb => "RightShoulder",
        Btn::Lt => "+LeftTrigger",
        Btn::Rt => "+RightTrigger",
        Btn::L3 => "LeftStick",
        Btn::R3 => "RightStick",
        Btn::Up => "DPadUp",
        Btn::Down => "DPadDown",
        Btn::Left => "DPadLeft",
        Btn::Right => "DPadRight",
    }
}

fn pad_keys(f: Flavor, p: &Player) -> Vec<(&'static str, String)> {
    let s = |x: &str| format!("SDL-{}/{x}", p.pad.index);
    let mut v = vec![
        (
            "Type",
            match f {
                Flavor::Pcsx2 => "DualShock2",
                Flavor::DuckStation => "AnalogController",
            }
            .to_string(),
        ),
        ("Up", s("DPadUp")),
        ("Down", s("DPadDown")),
        ("Left", s("DPadLeft")),
        ("Right", s("DPadRight")),
        ("Cross", s("FaceSouth")),
        ("Circle", s("FaceEast")),
        ("Square", s("FaceWest")),
        ("Triangle", s("FaceNorth")),
        ("Select", s("Back")),
        ("Start", s("Start")),
        ("L1", s("LeftShoulder")),
        ("R1", s("RightShoulder")),
        ("L2", s("+LeftTrigger")),
        ("R2", s("+RightTrigger")),
        ("L3", s("LeftStick")),
        ("R3", s("RightStick")),
        ("LUp", s("-LeftY")),
        ("LDown", s("+LeftY")),
        ("LLeft", s("-LeftX")),
        ("LRight", s("+LeftX")),
        ("RUp", s("-RightY")),
        ("RDown", s("+RightY")),
        ("RLeft", s("-RightX")),
        ("RRight", s("+RightX")),
        ("SmallMotor", s("SmallMotor")),
        ("LargeMotor", s("LargeMotor")),
    ];
    if f == Flavor::DuckStation {
        v.push(("Analog", s("Guide")));
    }
    v
}

pub fn intents(ctx: &PadCtx, f: Flavor) -> Vec<Intent> {
    let mut out = Vec::new();
    for p in ctx.players {
        let section = format!("Pad{}", p.n);
        for (k, v) in pad_keys(f, p) {
            out.push(Intent::new(
                "main",
                KeyPath::new(&[section.as_str(), k]),
                Value::Str(v),
                Domain::Pads,
                format!("joueur {} : {}", p.n, p.pad.name),
            ));
        }
    }
    let one = &ctx.players[0];
    let h = ctx.hotkeys;
    let chord = |b: Btn| {
        format!(
            "SDL-{0}/{1} & SDL-{0}/{2}",
            one.pad.index,
            input(h.modifier),
            input(b)
        )
    };
    let names: &[(&str, Btn, &str)] = match f {
        Flavor::Pcsx2 => &[
            ("OpenPauseMenu", h.menu, "F1"),
            ("SaveStateToSlot", h.save, "F2"),
            ("LoadStateFromSlot", h.load, "F4"),
            ("PreviousSaveStateSlot", h.slot_prev, "F6"),
            ("NextSaveStateSlot", h.slot_next, "F7"),
            ("HoldTurbo", h.fast_forward, ""),
            ("TogglePause", h.pause, "P"),
            ("Screenshot", h.screenshot, "F8"),
        ],
        Flavor::DuckStation => &[
            ("OpenPauseMenu", h.menu, "F1"),
            ("SaveSelectedSaveState", h.save, "F2"),
            ("LoadSelectedSaveState", h.load, "F4"),
            ("SelectPreviousSaveStateSlot", h.slot_prev, "F6"),
            ("SelectNextSaveStateSlot", h.slot_next, "F7"),
            ("FastForward", h.fast_forward, "Space"),
            ("Rewind", h.rewind, ""),
            ("TogglePause", h.pause, "P"),
            ("Screenshot", h.screenshot, "F8"),
        ],
    };
    for (name, b, key) in names {
        let mut v = vec![chord(*b)];
        if !key.is_empty() {
            v.push(format!("Keyboard/{key}"));
        }
        let value = if v.len() == 1 {
            Value::Str(v.remove(0))
        } else {
            Value::Many(v)
        };
        out.push(Intent::new(
            "main",
            KeyPath::new(&["Hotkeys", name]),
            value,
            Domain::Pads,
            "raccourcis communs",
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn pcsx2_player_one_and_hotkeys() {
        let (d, det) = install(
            "pcsx2-qt.exe",
            &["portable.ini"],
            &[("inis/PCSX2.ini", "pcsx2/PCSX2.ini")],
        );
        let p = players(vec![xbox(0), xbox(1)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "ps2",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("inis/PCSX2.ini"));
        assert!(text.contains("[Pad1]"));
        assert!(text.contains("Cross = SDL-0/FaceSouth"));
        assert!(text.contains("L2 = SDL-0/+LeftTrigger"));
        assert!(text.contains("LUp = SDL-0/-LeftY"));
        assert!(text.contains("[Pad2]") && text.contains("Cross = SDL-1/FaceSouth"));
        assert!(
            text.contains(
                "SaveStateToSlot = SDL-0/Back & SDL-0/RightShoulder\nSaveStateToSlot = Keyboard/F2"
            ) || text.contains(
                "SaveStateToSlot = SDL-0/Back & SDL-0/RightShoulder\r\nSaveStateToSlot = Keyboard/F2"
            )
        );
        assert!(text.contains("HoldTurbo = SDL-0/Back & SDL-0/+RightTrigger"));
    }

    #[test]
    fn duckstation_uses_its_own_names() {
        let (d, det) = install(
            "duckstation-qt-x64-ReleaseLTCG.exe",
            &["portable.txt"],
            &[("settings.ini", "duckstation/settings.ini")],
        );
        let p = players(vec![xbox(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "psx",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("settings.ini"));
        assert!(text.contains("Type = AnalogController"));
        assert!(text.contains("FastForward = SDL-0/Back & SDL-0/+RightTrigger"));
        assert!(text.contains("Rewind = SDL-0/Back & SDL-0/+LeftTrigger"));
    }
}
