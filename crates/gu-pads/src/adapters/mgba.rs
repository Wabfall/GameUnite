//! mGBA (`config.ini`): the pad of each player by its SDL GUID, and the buttons.
//!
//! `[gba.input.SDLC]` is the section of the pads SDL knows (`SDL_BINDING_CONTROLLER`). SDL names
//! the face buttons by label, so its A is the console's A on a Nintendo pad too. Game Boy games
//! use the same section.

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

const SECTION: &str = "gba.input.SDLC";

/// The console's buttons and the numbers of SDL's (`SDL_GameControllerButton`).
const BUTTONS: [(&str, i64); 10] = [
    ("A", 0),
    ("B", 1),
    ("Select", 4),
    ("Start", 6),
    ("L", 9),
    ("R", 10),
    ("Up", 11),
    ("Down", 12),
    ("Left", 13),
    ("Right", 14),
];

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let set = |key: String, value: Value, why: String| {
        Intent::new(
            "main",
            KeyPath::new(&[SECTION, key.as_str()]),
            value,
            Domain::Pads,
            why,
        )
    };
    let devices = ctx.players.iter().map(|p| {
        set(
            format!("device{}", p.n - 1),
            Value::Str(p.pad.guid_raw.clone()),
            format!("joueur {} : {}", p.n, p.pad.name),
        )
    });
    let buttons = BUTTONS
        .iter()
        .map(|(name, button)| set(format!("key{name}"), Value::Int(*button), "boutons".into()));
    devices.chain(buttons).collect()
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn each_player_has_a_pad_and_the_console_its_buttons() {
        let (d, det) = install("mGBA.exe", &["portable.ini"], &[]);
        std::fs::write(
            d.path().join("config.ini"),
            "[ports.qt]\nvolume=192\n\n[gba.input.SDLC]\nkeyA=3\ntiltAxisX=2\n",
        )
        .unwrap();
        let p = players(vec![xbox(0), pro(1)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "gba",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("config.ini"));
        for line in [
            "volume=192",
            "tiltAxisX=2",
            "device0=030000005e0400008e02000000007200",
            "device1=0300b7e67e0500000920000000006803",
            "keyA=0",
            "keyB=1",
            "keySelect=4",
            "keyRight=14",
        ] {
            assert!(text.lines().any(|l| l == line), "{line}\n{text}");
        }
    }
}
