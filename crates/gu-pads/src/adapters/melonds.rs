//! melonDS (`melonDS.toml`, `[Instance0.Joystick]`): each button of the console by its number on
//! player 1's pad. melonDS knows no pad by itself, and reads the numbers of SDL 2's joystick.

use super::PadCtx;
use crate::model::{Pad, PadType};
use gu_emu::{Domain, Intent, KeyPath, Value};

/// The console's buttons, SDL's names for them, and their number on a pad that SDL drives itself
/// (HIDAPI and RawInput: the same for all of them).
const BUTTONS: [(&str, &str, i64); 12] = [
    ("A", "a", 0),
    ("B", "b", 1),
    ("X", "x", 2),
    ("Y", "y", 3),
    ("Select", "back", 4),
    ("Start", "start", 6),
    ("L", "leftshoulder", 9),
    ("R", "rightshoulder", 10),
    ("Up", "dpup", 11),
    ("Down", "dpdown", 12),
    ("Left", "dpleft", 13),
    ("Right", "dpright", 14),
];

/// Whether SDL drives the pad itself: the 15th byte of the GUID names the driver. On Linux
/// melonDS comes from Flathub, where SDL 2 is a front for SDL 3: its numbers are those GameUnite
/// reads in the mapping.
fn driven_by_sdl2(pad: &Pad) -> bool {
    !cfg!(target_os = "linux") && matches!(pad.guid_raw.get(28..30), Some("68" | "72"))
}

/// melonDS's number for `b3`, `h0.4` (a hat) or `-a1` (an axis).
fn number(raw: &str) -> Option<i64> {
    if let Some(n) = raw.strip_prefix('b') {
        return n.parse().ok();
    }
    if let Some((hat, way)) = raw.strip_prefix('h').and_then(|h| h.split_once('.')) {
        return Some(0x100 | (hat.parse::<i64>().ok()? << 4) | way.parse::<i64>().ok()?);
    }
    let (way, axis) = match raw.strip_prefix('-') {
        Some(rest) => (1, rest),
        None => (0, raw.strip_prefix('+').unwrap_or(raw)),
    };
    let axis: i64 = axis.strip_prefix('a')?.parse().ok()?;
    Some(0x1_ffff | (way << 20) | (axis << 24))
}

/// The number of SDL's button `name` in the pad's mapping. SDL 3 names the face buttons by their
/// place: those of a Nintendo pad are the other way round.
fn in_mapping(pad: &Pad, name: &str) -> Option<i64> {
    let name = match (pad.kind == PadType::SwitchPro, name) {
        (true, "a") => "b",
        (true, "b") => "a",
        (true, "x") => "y",
        (true, "y") => "x",
        (_, other) => other,
    };
    pad.mapping
        .split(',')
        .filter_map(|part| part.split_once(':'))
        .find(|(k, _)| *k == name)
        .and_then(|(_, raw)| number(raw))
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let p = &ctx.players[0];
    let why = format!("joueur 1 : {}", p.pad.name);
    let set = |path: &[&str], value: i64| {
        Intent::new(
            "main",
            KeyPath::new(path),
            Value::Int(value),
            Domain::Pads,
            why.clone(),
        )
    };
    let buttons: Option<Vec<Intent>> = BUTTONS
        .iter()
        .map(|(console, sdl, known)| {
            let n = if driven_by_sdl2(&p.pad) {
                *known
            } else {
                in_mapping(&p.pad, sdl)?
            };
            Some(set(&["Instance0", "Joystick", console], n))
        })
        .collect();
    // Half a pad is worse than the settings of the player.
    let Some(mut out) = buttons else {
        return Vec::new();
    };
    out.push(set(&["Instance0", "JoystickID"], i64::from(p.pad.index)));
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::model::Hotkeys;

    fn numbers(pad: Pad) -> Vec<(String, String)> {
        let (_d, det) = install("melonDS.exe", &[], &[]);
        intents(&PadCtx {
            players: &players(vec![pad]),
            hotkeys: &Hotkeys::default(),
            system: "nds",
            det: &det,
        })
        .into_iter()
        .map(|i| (i.key.0.last().unwrap().clone(), i.value.text().unwrap()))
        .collect()
    }

    fn of(all: &[(String, String)], key: &str) -> i64 {
        let found = all.iter().find(|(k, _)| k == key).unwrap();
        found.1.parse().unwrap()
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn a_pad_driven_by_sdl_has_the_usual_numbers() {
        let all = numbers(pro(0));
        assert_eq!(all.len(), 13);
        assert_eq!((of(&all, "A"), of(&all, "Start")), (0, 6));
        assert_eq!((of(&all, "R"), of(&all, "Left")), (10, 13));
        assert_eq!(of(&all, "JoystickID"), 0);
    }

    #[test]
    fn another_pad_is_read_in_its_mapping() {
        let linux = Pad {
            guid_raw: "050000005e040000130b000011050000".into(),
            mapping: "050000005e040000130b000011050000,Xbox Wireless Controller,a:b0,b:b1,x:b3,y:b4,back:b10,start:b11,leftshoulder:b6,rightshoulder:b7,dpup:h0.1,dpright:h0.2,dpdown:h0.4,dpleft:-a6,".into(),
            ..xbox(1)
        };
        let all = numbers(linux.clone());
        assert_eq!((of(&all, "X"), of(&all, "Select")), (3, 10));
        assert_eq!((of(&all, "Up"), of(&all, "Down")), (0x101, 0x104));
        assert_eq!(of(&all, "Left"), 0x611_ffff);
        assert_eq!(of(&all, "JoystickID"), 1);

        let nintendo = Pad {
            kind: PadType::SwitchPro,
            ..linux.clone()
        };
        assert_eq!(of(&numbers(nintendo), "A"), 1, "the button that says A");

        let unknown = Pad {
            mapping: String::new(),
            ..linux
        };
        assert!(numbers(unknown).is_empty());
    }
}
