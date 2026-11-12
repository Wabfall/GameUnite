//! Azahar (`qt-config.ini`): top screen at 1:1 of the target (ref-configs `ECHELLES`).

use super::{set, QualityCtx};
use crate::tier::Tier;
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = crate::scale::factor(
        "n3ds",
        ctx.display.height,
        Tier::Medium,
        crate::scale::cap("azahar", ctx.tier),
    );
    vec![
        set(
            "main",
            &["Renderer", "resolution_factor"],
            Value::Int(f as i64),
            format!("écran du haut à 1 pour 1 (×{f})"),
        ),
        set(
            "main",
            &["Renderer", "resolution_factor\\default"],
            Value::str("false"),
            "valeur prise en compte",
        ),
        set(
            "main",
            &["Renderer", "graphics_api"],
            Value::Int(2),
            "Vulkan",
        ),
        set(
            "main",
            &["Renderer", "graphics_api\\default"],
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
    fn very_high_at_1440_is_save_nas() {
        let (_d, det) = det_dir("azahar.exe", &["user"]);
        let i = intents(&ctx_for(&det, "n3ds", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["Renderer", "resolution_factor"]).as_deref(),
            Some("6")
        );
        assert_eq!(
            value(&i, &["Renderer", "resolution_factor\\default"]).as_deref(),
            Some("false")
        );
        assert_eq!(
            value(&i, &["Renderer", "graphics_api"]).as_deref(),
            Some("2")
        );
        assert_eq!(
            value(&i, &["Renderer", "graphics_api\\default"]).as_deref(),
            Some("false")
        );
    }
}
