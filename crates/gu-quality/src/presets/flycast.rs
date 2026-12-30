//! Flycast (`emu.cfg`, `[config]`). The height of the picture is written in lines, from 480.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    let main = |key: &str, v: Value, why: String| set("main", &["config", key], v, why);
    vec![
        main(
            "rend.Resolution",
            Value::Int(480 * f as i64),
            format!("définition ×{f}"),
        ),
        main(
            "rend.AnisotropicFiltering",
            Value::Int(if ctx.light() { 1 } else { 16 }),
            "filtrage anisotrope".into(),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn the_picture_follows_the_screen() {
        let (_d, det) = det("flycast.exe", &[]);
        let lines = |height, tier| {
            let i = intents(&ctx_for(&det, "dreamcast", height, tier));
            value(&i, &["config", "rend.Resolution"])
        };
        assert_eq!(lines(1080, Tier::High).as_deref(), Some("1920"));
        assert_eq!(lines(1440, Tier::VeryHigh).as_deref(), Some("2400"));
        assert_eq!(lines(720, Tier::Light).as_deref(), Some("960"));
    }
}
