//! PCSX2 (`inis/PCSX2.ini`): reference `ref-configs/pc/emulateurs/pcsx2.ini`.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    let why = format!("définition ×{f} pour {} lignes", ctx.display.height);
    let gs = |k: &str, v: Value, w: &str| set("main", &["EmuCore/GS", k], v, w);
    vec![
        gs("upscale_multiplier", Value::Int(f as i64), &why),
        gs(
            "MaxAnisotropy",
            Value::Int(if ctx.light() { 0 } else { 16 }),
            "filtrage anisotrope",
        ),
        gs(
            "accurate_blending_unit",
            Value::Int(if ctx.light() { 1 } else { 2 }),
            "mélange des couleurs",
        ),
        gs(
            "VsyncEnable",
            Value::Bool(true),
            "synchronisation verticale",
        ),
        set(
            "main",
            &["EmuCore", "EnableWideScreenPatches"],
            Value::Bool(ctx.widescreen),
            "patchs écran large de PCSX2",
        ),
        set(
            "main",
            &["EmuCore", "EnableNoInterlacingPatches"],
            Value::Bool(true),
            "patchs anti-entrelacement de PCSX2",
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
        let (_d, det) = det("pcsx2-qt.exe", &["portable.ini"]);
        let i = intents(&ctx_for(&det, "ps2", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["EmuCore/GS", "upscale_multiplier"]).as_deref(),
            Some("6")
        );
        assert_eq!(
            value(&i, &["EmuCore/GS", "MaxAnisotropy"]).as_deref(),
            Some("16")
        );
        assert_eq!(
            value(&i, &["EmuCore/GS", "accurate_blending_unit"]).as_deref(),
            Some("2")
        );
        assert_eq!(
            value(&i, &["EmuCore/GS", "VsyncEnable"]).as_deref(),
            Some("true")
        );
        assert_eq!(
            value(&i, &["EmuCore", "EnableWideScreenPatches"]).as_deref(),
            Some("true")
        );
        assert_eq!(
            value(&i, &["EmuCore", "EnableNoInterlacingPatches"]).as_deref(),
            Some("true")
        );
    }

    #[test]
    fn light_keeps_it_cheap() {
        let (_d, det) = det("pcsx2-qt.exe", &["portable.ini"]);
        let i = intents(&ctx_for(&det, "ps2", 1080, Tier::Light));
        assert_eq!(
            value(&i, &["EmuCore/GS", "upscale_multiplier"]).as_deref(),
            Some("2")
        );
        assert_eq!(
            value(&i, &["EmuCore/GS", "MaxAnisotropy"]).as_deref(),
            Some("0")
        );
        assert_eq!(
            value(&i, &["EmuCore/GS", "accurate_blending_unit"]).as_deref(),
            Some("1")
        );
    }
}
