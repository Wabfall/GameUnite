use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

const TEMPLATE: &str = include_str!("../../templates/ryujinx-pad.json");

pub fn dotnet_guid(hex: &str) -> String {
    let b: Vec<&str> = (0..16).map(|i| &hex[i * 2..i * 2 + 2]).collect();
    format!(
        "{}{}{}{}-{}{}-{}{}-{}{}-{}{}{}{}{}{}",
        b[3],
        b[2],
        b[1],
        b[0],
        b[5],
        b[4],
        b[7],
        b[6],
        b[8],
        b[9],
        b[10],
        b[11],
        b[12],
        b[13],
        b[14],
        b[15]
    )
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let mut out = Vec::new();
    for (i, p) in ctx.players.iter().enumerate() {
        let same = ctx.players[..i]
            .iter()
            .filter(|o| o.pad.guid_raw == p.pad.guid_raw)
            .count();
        let id = format!("{same}-{}", dotnet_guid(&p.pad.guid_raw));
        let entry: serde_json::Value = serde_json::from_str(
            &TEMPLATE
                .replace("{RYU_ID}", &id)
                .replace("{N}", &p.n.to_string()),
        )
        .expect("template is JSON");
        let mut path = vec!["input_config".to_string(), i.to_string()];
        flatten(&entry, &mut path, &mut |path, v| {
            out.push(Intent::new(
                "main",
                KeyPath(path.to_vec()),
                v,
                Domain::Pads,
                format!("joueur {} : {}", p.n, p.pad.name),
            ));
        });
    }
    out
}

fn flatten(v: &serde_json::Value, path: &mut Vec<String>, f: &mut dyn FnMut(&[String], Value)) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, x) in m {
                path.push(k.clone());
                flatten(x, path, f);
                path.pop();
            }
        }
        serde_json::Value::String(s) => f(path, Value::Str(s.clone())),
        serde_json::Value::Bool(b) => f(path, Value::Bool(*b)),
        serde_json::Value::Number(n) => f(
            path,
            n.as_i64()
                .map(Value::Int)
                .unwrap_or(Value::Float(n.as_f64().unwrap_or(0.0))),
        ),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::test_util::*;
    use crate::adapters::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn dotnet_guid_is_little_endian_for_the_first_three_groups() {
        assert_eq!(
            dotnet_guid("030000005e0400008e02000000007200"),
            "00000003-045e-0000-8e02-000000007200"
        );
    }

    #[test]
    fn the_pad_id_uses_the_dotnet_guid() {
        let (d, det) = install(
            "ryujinx.exe",
            &["portable"],
            &[("portable/Config.json", "ryujinx/Config.json")],
        );
        let cfg = d.path().join("portable").join("Config.json");
        let stale = std::fs::read_to_string(&cfg).unwrap().replace(
            "\"id\": \"0-69b90003-045e-0000-8e02-000000007200\"",
            "\"id\": \"stale\"",
        );
        std::fs::write(&cfg, stale).unwrap();

        let p = players(vec![xbox(0)]);
        let i = all(&PadCtx {
            players: &p,
            hotkeys: &Hotkeys::default(),
            system: "switch",
            det: &det,
        });
        let text = applied(&det, &i, &cfg);
        let j: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            j["input_config"][0]["id"],
            format!("0-{}", dotnet_guid(&p[0].pad.guid_raw))
        );
    }
}
