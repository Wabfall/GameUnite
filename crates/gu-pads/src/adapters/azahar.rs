//! Azahar: the `[Controls]` lines of the verified template, every `guid:` set to player 1's
//! pad (Azahar has one player).

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

const TEMPLATE: &str = include_str!("../../templates/azahar-controls.txt");

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let p = &ctx.players[0];
    let why = format!("joueur 1 : {}", p.pad.name);
    let mut out = Vec::new();
    for line in TEMPLATE.lines().filter(|l| !l.trim().is_empty()) {
        let line = line.replace("{GUID}", &p.pad.guid_raw);
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        out.push(Intent::new(
            "main",
            KeyPath::new(&["Controls", k]),
            Value::str(v),
            Domain::Pads,
            why.clone(),
        ));
        if !k.ends_with("\\default") {
            let default = format!("{k}\\default");
            out.push(Intent::new(
                "main",
                KeyPath::new(&["Controls", default.as_str()]),
                Value::str("false"),
                Domain::Pads,
                why.clone(),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn every_guid_is_player_ones_raw_guid() {
        let (d, det) = install(
            "azahar.exe",
            &["user"],
            &[("user/config/qt-config.ini", "azahar/qt-config.ini")],
        );
        let p = players(vec![pro(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "3ds",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("user/config/qt-config.ini"));
        let controls = text
            .split("[Controls]")
            .nth(1)
            .unwrap()
            .split("\n[")
            .next()
            .unwrap();
        let guid = &p[0].pad.guid_raw;
        let lines: Vec<&str> = controls.lines().filter(|l| l.contains("guid:")).collect();
        assert!(!lines.is_empty(), "no guid: line in [Controls]");
        for line in lines {
            assert!(line.contains(&format!("guid:{guid}")), "{line}");
        }
        assert!(!text.contains("{GUID}"));
        assert!(text.contains("profiles\\1\\button_a\\default=false"));
        assert!(text.contains("profiles\\1\\motion_device\\default=false"));
    }
}
