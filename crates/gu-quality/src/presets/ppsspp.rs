//! PPSSPP (`PSP/SYSTEM/ppsspp.ini`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set(
            "main",
            &["Graphics", "InternalResolution"],
            Value::Int(f as i64),
            format!("définition ×{f}"),
        ),
        set(
            "main",
            &["Graphics", "AnisotropyLevel"],
            Value::Int(if ctx.light() { 0 } else { 4 }),
            "filtrage anisotrope 16x",
        ),
        set(
            "main",
            &["Graphics", "VSyncInterval"],
            Value::Bool(true),
            "synchronisation verticale",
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
        let (_d, det) = det("PPSSPPWindows64.exe", &[]);
        let i = intents(&ctx_for(&det, "psp", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["Graphics", "InternalResolution"]).as_deref(),
            Some("6")
        );
        assert_eq!(
            value(&i, &["Graphics", "AnisotropyLevel"]).as_deref(),
            Some("4")
        );
        assert_eq!(
            value(&i, &["Graphics", "VSyncInterval"]).as_deref(),
            Some("true")
        );
    }

    #[test]
    fn light_keeps_it_cheap() {
        let (_d, det) = det("PPSSPPWindows64.exe", &[]);
        let i = intents(&ctx_for(&det, "psp", 1080, Tier::Light));
        assert_eq!(
            value(&i, &["Graphics", "InternalResolution"]).as_deref(),
            Some("2")
        );
        assert_eq!(
            value(&i, &["Graphics", "AnisotropyLevel"]).as_deref(),
            Some("0")
        );
    }
}
