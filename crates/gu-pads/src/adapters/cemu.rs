use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

const TEMPLATE: &str = include_str!("../../templates/cemu-sdl.xml");
const TEMPLATE_PRO: &str = include_str!("../../templates/cemu-sdl-pro.xml");
const ROLES: [&str; 4] = ["controller0", "controller1", "controller2", "controller3"];

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    ctx.players
        .iter()
        .map(|p| {
            let template = if p.n > 1 { TEMPLATE_PRO } else { TEMPLATE };
            let text = template
                .replace("{INDEX}", &p.pad.index.to_string())
                .replace("{GUID}", &p.pad.guid_raw)
                .replace("{NAME}", &p.pad.name)
                .replace("{MOTION}", if p.pad.sensors { "1" } else { "0" });
            Intent::new(
                ROLES[p.n as usize - 1],
                KeyPath::whole(),
                Value::Str(text),
                Domain::Pads,
                format!("joueur {} : {}", p.n, p.pad.name),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::test_util::*;
    use crate::adapters::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    fn install_cemu() -> (tempfile::TempDir, gu_emu::Detected) {
        install(
            "cemu.exe",
            &["settings.xml"],
            &[("controllerProfiles/controller0.xml", "cemu/controller0.xml")],
        )
    }

    fn expected(template: &str, p: &crate::model::Player, motion: &str) -> String {
        template
            .replace("{INDEX}", &p.pad.index.to_string())
            .replace("{GUID}", &p.pad.guid_raw)
            .replace("{NAME}", &p.pad.name)
            .replace("{MOTION}", motion)
    }

    #[test]
    fn controller0_is_the_gamepad_template() {
        let (d, det) = install_cemu();
        let p = players(vec![xbox(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "wiiu",
            det: &det,
        });
        let text = applied(
            &det,
            &i,
            &d.path().join("controllerProfiles/controller0.xml"),
        );
        assert_eq!(text, expected(TEMPLATE, &p[0], "0"));
    }

    #[test]
    fn a_pro_controller_turns_motion_on() {
        let (d, det) = install_cemu();
        let p = players(vec![pro(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "wiiu",
            det: &det,
        });
        let text = applied(
            &det,
            &i,
            &d.path().join("controllerProfiles/controller0.xml"),
        );
        assert_eq!(text, expected(TEMPLATE, &p[0], "1"));
    }

    #[test]
    fn players_two_to_four_use_the_pro_template() {
        let (d, det) = install_cemu();
        let p = players(vec![xbox(0), pro(1)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "wiiu",
            det: &det,
        });
        let text = applied(
            &det,
            &i,
            &d.path().join("controllerProfiles/controller1.xml"),
        );
        assert_eq!(text, expected(TEMPLATE_PRO, &p[1], "1"));
    }
}
