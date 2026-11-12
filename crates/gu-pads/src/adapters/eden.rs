//! Eden: `player_<N>_<key>=` lines of qt-config.ini from the verified template; GUID of the
//! XInput pass without CRC; ports numbered per GUID (identical pads: 0, 1, 2…).

use super::PadCtx;
use crate::model::no_crc;
use gu_emu::{Domain, Intent, KeyPath, Value};

const TEMPLATE: &str = include_str!("../../templates/eden-player.txt");

/// Port of each player: rank among the players with the same GUID.
fn ports(ctx: &PadCtx) -> Vec<u32> {
    ctx.players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            ctx.players[..i]
                .iter()
                .filter(|o| o.pad.guid_xinput == p.pad.guid_xinput)
                .count() as u32
        })
        .collect()
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let mut out = Vec::new();
    for (p, port) in ctx.players.iter().zip(ports(ctx)) {
        let n = p.n - 1;
        let guid = no_crc(&p.pad.guid_xinput);
        let why = format!("joueur {} : {}", p.n, p.pad.name);
        let motion = if p.pad.sensors {
            format!("\"engine:sdl,motion:0,port:{port},guid:{guid}\"")
        } else {
            "[empty]".to_string()
        };
        for line in TEMPLATE.lines().filter(|l| !l.trim().is_empty()) {
            let line = line
                .replace("{N}", &n.to_string())
                .replace("{GUID_NOCRC}", &guid)
                .replace("{PORT}", &port.to_string())
                .replace("{MOTION}", &motion);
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
            let default = format!("{k}\\default");
            out.push(Intent::new(
                "main",
                KeyPath::new(&["Controls", default.as_str()]),
                Value::str("false"),
                Domain::Pads,
                why.clone(),
            ));
        }
        for (k, v) in [
            (format!("player_{n}_connected\\default"), "false"),
            (format!("player_{n}_connected"), "true"),
            (format!("player_{n}_type\\default"), "false"),
            (format!("player_{n}_type"), "0"),
        ] {
            out.push(Intent::new(
                "main",
                KeyPath::new(&["Controls", k.as_str()]),
                Value::str(v),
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
    use crate::model::{no_crc, Hotkeys};

    #[test]
    fn two_identical_pads_get_ports_0_and_1() {
        let (d, det) = install(
            "eden.exe",
            &["user"],
            &[("user/config/qt-config.ini", "eden/qt-config.ini")],
        );
        let p = players(vec![xbox(0), xbox(1)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "switch",
            det: &det,
        });
        let text = applied(&det, &i, &d.path().join("user/config/qt-config.ini"));
        let guid = no_crc("030012345e0400008e02000014017801");
        assert!(text.contains(&format!("port:0,guid:{guid}")), "{}", &guid);
        assert!(text.contains(&format!("port:1,guid:{guid}")), "{}", &guid);
        assert!(text.contains("player_1_connected=true"));
        assert!(text.contains("player_1_connected\\default=false"));
        assert!(text.contains("player_1_type=0"));
        assert!(text.contains("player_1_type\\default=false"));
        assert!(text.contains("player_1_button_a\\default=false"));
    }
}
