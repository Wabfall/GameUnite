//! Dolphin (`GFX.ini`, `Dolphin.ini`): reference `ref-configs/pc/dolphin/GFX.ini`.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set(
            "gfx",
            &["Settings", "InternalResolution"],
            Value::Int(f as i64),
            format!("définition ×{f}"),
        ),
        set(
            "gfx",
            &["Enhancements", "MaxAnisotropy"],
            Value::Int(if ctx.light() { 0 } else { 4 }),
            "filtrage anisotrope 16x",
        ),
        set(
            "gfx",
            &["Settings", "ShaderCompilationMode"],
            Value::Int(2),
            "ubershaders hybrides : pas de saccades",
        ),
        set(
            "gfx",
            &["Hardware", "VSync"],
            Value::str("True"),
            "synchronisation verticale",
        ),
        set(
            "main",
            &["Core", "GFXBackend"],
            Value::str(ctx.native_backend()),
            "pilote graphique",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::hardware::{Display, GpuVendor};
    use crate::tier::Tier;

    #[test]
    fn very_high_at_1440_is_save_nas() {
        let (_d, det) = det_dir("Dolphin.exe", &["User"]);
        let i = intents(&ctx_for(&det, "gc", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["Settings", "InternalResolution"]).as_deref(),
            Some("5")
        );
        assert_eq!(
            value(&i, &["Enhancements", "MaxAnisotropy"]).as_deref(),
            Some("4")
        );
        assert_eq!(
            value(&i, &["Settings", "ShaderCompilationMode"]).as_deref(),
            Some("2")
        );
        assert_eq!(value(&i, &["Hardware", "VSync"]).as_deref(), Some("True"));
        assert_eq!(
            value(&i, &["Core", "GFXBackend"]).as_deref(),
            Some(backend("Vulkan"))
        );
    }

    #[test]
    fn intel_gets_d3d12() {
        let (_d, det) = det_dir("Dolphin.exe", &["User"]);
        let ctx = QualityCtx {
            det: &det,
            system: "gc",
            display: Display {
                width: 3440,
                height: 1440,
                hz: 144,
            },
            tier: Tier::VeryHigh,
            vendor: GpuVendor::Intel,
            widescreen: true,
        };
        let i = intents(&ctx);
        assert_eq!(
            value(&i, &["Core", "GFXBackend"]).as_deref(),
            Some(backend("D3D12")),
            "Direct3D only exists on Windows: an Intel Mac gets Metal"
        );
    }
}
