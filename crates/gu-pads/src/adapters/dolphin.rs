//! Dolphin: GCPadNew.ini, WiimoteNew.ini (Classic Controller), Hotkeys.ini. One device per
//! player: `XInput/<slot>/Gamepad` for an XInput pad, else `SDL/<n>/<name>`.

use super::PadCtx;
use crate::model::{Btn, PadType, Player};
use gu_emu::{Domain, Intent, KeyPath, Value};

fn device(p: &Player) -> String {
    match p.pad.xinput_slot {
        Some(s) => format!("XInput/{s}/Gamepad"),
        None => format!("SDL/0/{}", p.pad.name),
    }
}

/// Dolphin's input names: XInput names the face buttons by label, SDL by position.
fn name(p: &Player, b: Btn) -> &'static str {
    let xinput = p.pad.xinput_slot.is_some();
    match b {
        Btn::South => {
            if xinput {
                "Button A"
            } else {
                "Button S"
            }
        }
        Btn::East => {
            if xinput {
                "Button B"
            } else {
                "Button E"
            }
        }
        Btn::West => {
            if xinput {
                "Button X"
            } else {
                "Button W"
            }
        }
        Btn::North => {
            if xinput {
                "Button Y"
            } else {
                "Button N"
            }
        }
        Btn::Back => "Back",
        Btn::Start => "Start",
        Btn::Lb => "Shoulder L",
        Btn::Rb => "Shoulder R",
        Btn::Lt => "Trigger L",
        Btn::Rt => "Trigger R",
        Btn::L3 => "Thumb L",
        Btn::R3 => "Thumb R",
        Btn::Up => "Pad N",
        Btn::Down => "Pad S",
        Btn::Left => "Pad W",
        Btn::Right => "Pad E",
    }
}

fn q(s: &str) -> String {
    format!("`{s}`")
}

/// GameCube/Classic face buttons: `(A, B, X, Y)`; by label for a Pro Controller.
fn faces(p: &Player) -> [Btn; 4] {
    if p.pad.kind == PadType::SwitchPro {
        [Btn::East, Btn::South, Btn::North, Btn::West]
    } else {
        [Btn::South, Btn::West, Btn::East, Btn::North]
    }
}

fn sticks(group: &str, right: bool) -> Vec<(String, String)> {
    let a = if right { "Right" } else { "Left" };
    vec![
        (format!("{group}/Up"), q(&format!("{a} Y+"))),
        (format!("{group}/Down"), q(&format!("{a} Y-"))),
        (format!("{group}/Left"), q(&format!("{a} X-"))),
        (format!("{group}/Right"), q(&format!("{a} X+"))),
    ]
}

fn dpad(p: &Player, group: &str) -> Vec<(String, String)> {
    [
        ("Up", Btn::Up),
        ("Down", Btn::Down),
        ("Left", Btn::Left),
        ("Right", Btn::Right),
    ]
    .into_iter()
    .map(|(d, b)| (format!("{group}/{d}"), q(name(p, b))))
    .collect()
}

fn gc(p: &Player) -> Vec<(String, String)> {
    let [a, b, x, y] = faces(p);
    let mut v = vec![
        ("Device".to_string(), device(p)),
        ("Buttons/A".into(), q(name(p, a))),
        ("Buttons/B".into(), q(name(p, b))),
        ("Buttons/X".into(), q(name(p, x))),
        ("Buttons/Y".into(), q(name(p, y))),
        ("Buttons/Z".into(), q(name(p, Btn::Rb))),
        ("Buttons/Start".into(), q(name(p, Btn::Start))),
        ("Triggers/L".into(), q(name(p, Btn::Lt))),
        ("Triggers/R".into(), q(name(p, Btn::Rt))),
        ("Triggers/L-Analog".into(), q(name(p, Btn::Lt))),
        ("Triggers/R-Analog".into(), q(name(p, Btn::Rt))),
        (
            "Rumble/Motor".into(),
            format!("{} | {}", q("Motor L"), q("Motor R")),
        ),
    ];
    v.extend(sticks("Main Stick", false));
    v.extend(sticks("C-Stick", true));
    v.extend(dpad(p, "D-Pad"));
    v
}

fn classic(p: &Player) -> Vec<(String, String)> {
    let [a, b, x, y] = faces(p);
    let mut v = vec![
        ("Device".to_string(), device(p)),
        ("Source".into(), "1".into()),
        ("Extension".into(), "Classic".into()),
        ("Classic/Buttons/A".into(), q(name(p, a))),
        ("Classic/Buttons/B".into(), q(name(p, b))),
        ("Classic/Buttons/X".into(), q(name(p, x))),
        ("Classic/Buttons/Y".into(), q(name(p, y))),
        ("Classic/Buttons/ZL".into(), q(name(p, Btn::Lt))),
        ("Classic/Buttons/ZR".into(), q(name(p, Btn::Rt))),
        ("Classic/Buttons/-".into(), q(name(p, Btn::Back))),
        ("Classic/Buttons/+".into(), q(name(p, Btn::Start))),
        ("Classic/Triggers/L".into(), q(name(p, Btn::Lb))),
        ("Classic/Triggers/R".into(), q(name(p, Btn::Rb))),
        ("Classic/Triggers/L-Analog".into(), q(name(p, Btn::Lb))),
        ("Classic/Triggers/R-Analog".into(), q(name(p, Btn::Rb))),
    ];
    v.extend(sticks("Classic/Left Stick", false));
    v.extend(sticks("Classic/Right Stick", true));
    v.extend(dpad(p, "Classic/D-Pad"));
    v
}

fn kb(k: &str) -> String {
    format!("`DInput/0/Keyboard Mouse:{k}`")
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let mut out = Vec::new();
    let push =
        |out: &mut Vec<Intent>, role: &'static str, sec: &str, k: &str, v: String, why: &str| {
            out.push(Intent::new(
                role,
                KeyPath::new(&[sec, k]),
                Value::Str(v),
                Domain::Pads,
                why,
            ));
        };
    for p in ctx.players {
        let why = format!("joueur {} : {}", p.n, p.pad.name);
        for (k, v) in gc(p) {
            push(&mut out, "gcpad", &format!("GCPad{}", p.n), &k, v, &why);
        }
        for (k, v) in classic(p) {
            push(&mut out, "wiimote", &format!("Wiimote{}", p.n), &k, v, &why);
        }
        push(
            &mut out,
            "main",
            "Core",
            &format!("SIDevice{}", p.n - 1),
            "6".into(),
            &why,
        );
    }
    push(
        &mut out,
        "main",
        "Input",
        "BackgroundInput",
        "True".into(),
        "manette même sans le focus",
    );
    let one = &ctx.players[0];
    let h = ctx.hotkeys;
    let chord = |b: Btn, key: &str| {
        format!(
            "({} & {}) | {}",
            q(name(one, h.modifier)),
            q(name(one, b)),
            kb(key)
        )
    };
    push(
        &mut out,
        "hotkeys",
        "Hotkeys",
        "Device",
        device(one),
        "raccourcis communs",
    );
    for (k, b, key) in [
        ("Save State/Save to Selected Slot", h.save, "F2"),
        ("Load State/Load from Selected Slot", h.load, "F4"),
        (
            "Other State Hotkeys/Decrease Selected State Slot",
            h.slot_prev,
            "F6",
        ),
        (
            "Other State Hotkeys/Increase Selected State Slot",
            h.slot_next,
            "F7",
        ),
        (
            "Emulation Speed/Disable Emulation Speed Limit",
            h.fast_forward,
            "SPACE",
        ),
        ("General/Take Screenshot", h.screenshot, "F8"),
        ("General/Toggle Pause", h.pause, "P"),
    ] {
        push(
            &mut out,
            "hotkeys",
            "Hotkeys",
            k,
            chord(b, key),
            "raccourcis communs",
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn gamecube_wii_and_hotkeys() {
        let files = [
            ("User/Config/GCPadNew.ini", "dolphin/GCPadNew.ini"),
            ("User/Config/WiimoteNew.ini", "dolphin/WiimoteNew.ini"),
            ("User/Config/Hotkeys.ini", "dolphin/Hotkeys.ini"),
            ("User/Config/Dolphin.ini", "dolphin/Dolphin.ini"),
        ];
        let (d, det) = install("Dolphin.exe", &["portable.txt"], &files);
        let p = players(vec![xbox(0), pro(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "gc",
            det: &det,
        });
        let gc = applied(&det, &i, &d.path().join("User/Config/GCPadNew.ini"));
        assert!(gc.contains("[GCPad1]"));
        assert!(gc.contains("Device = XInput/0/Gamepad"));
        assert!(
            gc.contains("Buttons/A = `Button A`"),
            "Xbox: GameCube A on the bottom button"
        );
        assert!(gc.contains("Device = SDL/0/Nintendo Switch Pro Controller"));
        assert!(
            gc.contains("Buttons/A = `Button E`"),
            "Pro Controller: by label"
        );
        assert!(gc.contains("Main Stick/Up = `Left Y+`"));
        let main = std::fs::read_to_string(d.path().join("User/Config/Dolphin.ini")).unwrap();
        assert!(main.contains("SIDevice0 = 6") && main.contains("SIDevice1 = 6"));
        assert!(main.contains("BackgroundInput = True"));
        let hk = std::fs::read_to_string(d.path().join("User/Config/Hotkeys.ini")).unwrap();
        assert!(hk.contains(
            "Save State/Save to Selected Slot = (`Back` & `Shoulder R`) | `DInput/0/Keyboard Mouse:F2`"
        ));
    }
}
