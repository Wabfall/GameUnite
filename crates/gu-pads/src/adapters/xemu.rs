//! xemu: pad of each player by its RawInput GUID (`xemu.toml`, `[input.bindings]`).
//!
//! `[input] gamepad_mappings` is an inline array of tables, which the gu-emu TOML editor cannot
//! address; that key is left alone (xemu keeps the `portN` bindings below).
//!
//! TODO(xemu): write the `gamepad_id` entry of `gamepad_mappings` once gu-emu can edit an
//! inline array of tables.

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    ctx.players
        .iter()
        .map(|p| {
            let port = format!("port{}", p.n);
            Intent::new(
                "main",
                KeyPath::new(&["input", "bindings", port.as_str()]),
                Value::Str(p.pad.guid_raw.clone()),
                Domain::Pads,
                format!("joueur {} : {}", p.n, p.pad.name),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;
    use gu_emu::toml::Toml;
    use gu_emu::{Doc, KeyPath, Value};

    #[test]
    fn player_one_is_port1() {
        let (d, det) = install(
            "xemu.exe",
            &["xemu.toml"],
            &[("xemu.toml", "xemu/xemu.toml")],
        );
        let p = players(vec![xbox(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "xbox",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("xemu.toml"));
        let t = Toml::parse(&text).unwrap();
        assert_eq!(
            t.get(&KeyPath::new(&["input", "bindings", "port1"])),
            Some(Value::str(p[0].pad.guid_raw.clone()))
        );
        assert_eq!(
            t.get(&KeyPath::new(&["input", "bindings", "port1"])),
            Some(Value::str("030000005e0400008e02000000007200"))
        );
    }

    #[test]
    fn four_players_fill_ports_1_to_4() {
        let (d, det) = install(
            "xemu.exe",
            &["xemu.toml"],
            &[("xemu.toml", "xemu/xemu.toml")],
        );
        let p = players(vec![xbox(0), xbox(1), xbox(2), xbox(3)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "xbox",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("xemu.toml"));
        let t = Toml::parse(&text).unwrap();
        for n in 1..=4 {
            let key = format!("port{n}");
            assert_eq!(
                t.get(&KeyPath::new(&["input", "bindings", key.as_str()])),
                Some(Value::str(p[n - 1].pad.guid_raw.clone())),
                "port{n}"
            );
        }
    }
}
