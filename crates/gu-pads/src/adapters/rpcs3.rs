use super::PadCtx;
use crate::model::Player;
use gu_emu::{Domain, Intent, KeyPath, Value};

fn device_name(p: &Player, ctx: &PadCtx) -> String {
    let base: &str = if p.pad.vendor == 0x045e {
        "XInput Controller"
    } else {
        &p.pad.name
    };
    let rank = ctx.players[..(p.n as usize - 1)]
        .iter()
        .filter(|o| {
            let other = if o.pad.vendor == 0x045e {
                "XInput Controller"
            } else {
                o.pad.name.as_str()
            };
            other == base
        })
        .count()
        + 1;
    format!("{base} {rank}")
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    ctx.players
        .iter()
        .flat_map(|p| {
            let block = format!("Player {} Input", p.n);
            let why = format!("joueur {} : {}", p.n, p.pad.name);
            [
                Intent::new(
                    "input",
                    KeyPath::new(&[block.as_str(), "Handler"]),
                    Value::str("SDL"),
                    Domain::Pads,
                    why.clone(),
                ),
                Intent::new(
                    "input",
                    KeyPath::new(&[block.as_str(), "Device"]),
                    Value::Str(device_name(p, ctx)),
                    Domain::Pads,
                    why,
                ),
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::test_util::*;
    use crate::adapters::{intents as all, PadCtx};
    use crate::model::Hotkeys;
    use gu_emu::{ApplyOpts, RealDirs, Registry};

    fn input_file(d: &tempfile::TempDir) -> std::path::PathBuf {
        d.path()
            .join("config")
            .join("input_configs")
            .join("global")
            .join("Default.yml")
    }

    #[test]
    fn player_one_xbox_uses_the_xinput_name() {
        let (d, det) = install(
            "rpcs3.exe",
            &[],
            &[(
                "config/input_configs/global/Default.yml",
                "rpcs3/Default.yml",
            )],
        );
        let p = players(vec![xbox(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "ps3",
            det: &det,
        });
        let text = applied(&det, &i, &input_file(&d));
        assert!(text.contains("Player 1 Input:\n  Handler: SDL\n  Device: XInput Controller 1"));
    }

    #[test]
    fn player_one_pro_uses_its_sdl_name() {
        let (d, det) = install(
            "rpcs3.exe",
            &[],
            &[(
                "config/input_configs/global/Default.yml",
                "rpcs3/Default.yml",
            )],
        );
        let p = players(vec![pro(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "ps3",
            det: &det,
        });
        let text = applied(&det, &i, &input_file(&d));
        assert!(text.contains("  Device: Nintendo Switch Pro Controller 1"));
    }

    #[test]
    fn devices_of_the_same_base_are_ranked() {
        let (_d, det) = install("rpcs3.exe", &[], &[]);
        let p = players(vec![xbox(0), xbox(1), pro(2)]);
        let ctx = PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "ps3",
            det: &det,
        };
        assert_eq!(device_name(&p[0], &ctx), "XInput Controller 1");
        assert_eq!(device_name(&p[1], &ctx), "XInput Controller 2");
        assert_eq!(device_name(&p[2], &ctx), "Nintendo Switch Pro Controller 1");
    }

    #[test]
    fn a_missing_player_two_block_is_reported_but_player_one_is_written() {
        let (d, det) = install(
            "rpcs3.exe",
            &[],
            &[(
                "config/input_configs/global/Default.yml",
                "rpcs3/Default.yml",
            )],
        );
        let p = players(vec![pro(0), xbox(1)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "ps3",
            det: &det,
        });
        let mut reg = Registry::default();
        let r = gu_emu::apply(
            &det,
            &i,
            &mut reg,
            &ApplyOpts {
                dry_run: false,
                is_running: &|_| false,
                env: &RealDirs,
                now: 0,
            },
        );
        assert!(!r.errors.is_empty());
        let text = std::fs::read_to_string(input_file(&d)).unwrap();
        assert!(text.contains("  Device: Nintendo Switch Pro Controller 1"));
    }
}
