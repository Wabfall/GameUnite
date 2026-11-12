//! Eden (`qt-config.ini`). `resolution_setup`: 6 = 2x, 7 = 3x (verified in ref-configs); 2 = 1x.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

fn setup_value(factor: u32) -> i64 {
    match factor {
        0 | 1 => 2,
        2 => 6,
        _ => 7,
    }
}

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set(
            "main",
            &["Renderer", "resolution_setup"],
            Value::Int(setup_value(f)),
            format!("définition ×{f}"),
        ),
        set(
            "main",
            &["Renderer", "resolution_setup\\default"],
            Value::str("false"),
            "valeur prise en compte",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn eden_values_are_save_nas() {
        let (_d, det) = det_dir("eden.exe", &["user"]);
        let i = intents(&ctx_for(&det, "switch", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["Renderer", "resolution_setup"]).as_deref(),
            Some("7")
        );
        assert_eq!(
            value(&i, &["Renderer", "resolution_setup\\default"]).as_deref(),
            Some("false")
        );
        let i = intents(&ctx_for(&det, "switch", 1080, Tier::High));
        assert_eq!(
            value(&i, &["Renderer", "resolution_setup"]).as_deref(),
            Some("6")
        );
        let i = intents(&ctx_for(&det, "switch", 1080, Tier::Light));
        assert_eq!(
            value(&i, &["Renderer", "resolution_setup"]).as_deref(),
            Some("2")
        );
    }
}
